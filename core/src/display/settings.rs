//! Display Properties' Settings tab (2026-12-12, the person: "have the color mode on the display
//! properties where it is on real systems ... Other things can be grayed out in those classic
//! settings for now"): where Windows 95, 98 and 2000 set the screen's colours. Each look's page as
//! its Reference PC showed it (`vm/<pc>-truecolor-display-settings`): 98's from its DESK.CPL dialog
//! 159 and 2000's from its desk.cpl dialog 157 (`private/probes/display/dialogs-*-desk.txt`, as the
//! PCs showed them with one screen), 95's measured off its capture (its page is OSR2's, whose template
//! was not among the files copied; `private/probes/display-settings`).
//!
//! Only the colours' list works: it offers the colour modes Bevel95 has (16, 256, True Color) in that
//! Windows' own words (its desk.cpl string table: 98 "16 Color", "256 Color", "True Color (32 bit)";
//! 2000 "16 Colors", "256 Colors", "True Color (32 bit)"; 95 the same as 98, PROVISIONAL: its words
//! were not read off its PC). OK and Apply put the chosen mode into effect as the Bevel95 menu's
//! Colors does. Everything else is drawn as the PC showed it but grayed and inert: the screen-area
//! slider and its words, the buttons, 98's and 95's boxes, 95's Font size; the monitor stays drawn
//! and shows the look's desktop color (its picture on the PCs is a sample desktop of each Windows,
//! not cut). The colour bar under the list is the PCs' True Color bar (cut from the captures: 95 and
//! 98 alike, 2000's its own), drawn in the screen's colours like every picture without its own
//! 16- or 256-color drawing (PROVISIONAL: the old Windows drew another bar for each mode).

use crate::dialog;
use crate::display::effects::{grayed_check, grayed_combo};
use crate::display::form::{ORIGIN, du};
use crate::fb::{Framebuffer, Rect};
use crate::properties::group_box;
use crate::text::Font;
use crate::theme::{Depth, Era, Theme, rgb};

/// The colour bar under the list (one row of 153 pixels, repeated 13 times inside a sunken line).
const SPECTRUM_9X: &[u8] = crate::art::bytes("display/spectrum", crate::art::Look::Win98);
const SPECTRUM_2000: &[u8] = crate::art::bytes("display/spectrum", crate::art::Look::Win2000);

/// The colour modes in the list's order (Windows listed them from the fewest colours up).
pub const MODES: [Depth; 3] = [Depth::Sixteen, Depth::TwoFiftySix, Depth::TrueColor];

/// What look `era`'s list calls colour mode `depth`.
pub fn mode_name(era: Era, depth: Depth) -> &'static str {
    match (era, depth) {
        (Era::Win2000, Depth::Sixteen) => "16 Colors",
        (Era::Win2000, Depth::TwoFiftySix) => "256 Colors",
        (_, Depth::Sixteen) => "16 Color",
        (_, Depth::TwoFiftySix) => "256 Color",
        (_, Depth::TrueColor) => "True Color (32 bit)",
    }
}

/// The page's parts in the window's pixels, for one look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Where the monitor picture's top-left corner goes (`display::paint_monitor_layer`).
    pub monitor: (i32, i32),
    /// 98's and 2000's "Display:" and the line under it (95 had neither).
    pub display: Option<((i32, i32), (i32, i32))>,
    /// The colours' group (its control rectangle: the label's top) and label.
    pub colors_group: Rect,
    pub colors_label: &'static str,
    /// The colours' list's closed field (21 high).
    pub field: Rect,
    /// The colour bar's sunken rectangle.
    pub spectrum: Rect,
    pub area_group: Rect,
    pub area_label: &'static str,
    /// The slider (the trackbar's control rectangle), its two words, the line under it (centered).
    pub slider: Rect,
    pub less: (i32, i32),
    pub more: (i32, i32),
    pub pixels: Rect,
    /// 95's Font size group, its list and the line under it.
    pub font_group: Option<Rect>,
    pub font_field: Option<Rect>,
    pub font_note: Option<(i32, i32)>,
    /// A grayed box (its control rectangle), its words, ticked.
    pub check: Option<(Rect, &'static str, bool)>,
    /// The grayed push buttons.
    pub buttons: Vec<(Rect, &'static str)>,
}

pub fn layout(era: Era) -> Layout {
    let o = ORIGIN;
    let at = |r: Rect| (r.x, r.y);
    match era {
        // Its capture's own pixels (window at 66, 66).
        Era::Win95 => Layout {
            monitor: (110, 60),
            display: None,
            colors_group: Rect::new(24, 235, 173, 65),
            colors_label: "&Color palette",
            field: Rect::new(33, 251, 155, 21),
            spectrum: Rect::new(33, 277, 155, 15),
            area_group: Rect::new(207, 235, 173, 65),
            area_label: "&Desktop area",
            slider: Rect::new(247, 251, 87, 24),
            less: (216, 251),
            more: (342, 251),
            pixels: Rect::new(217, 282, 150, 13),
            font_group: Some(Rect::new(24, 303, 356, 65)),
            font_field: Some(Rect::new(33, 319, 338, 21)),
            font_note: Some((33, 348)),
            check: Some((Rect::new(24, 380, 220, 13), "&Show settings icon on task bar", false)),
            buttons: vec![(Rect::new(238, 376, 141, 23), "Ad&vanced Properties")],
        },
        // DESK.CPL dialog 159 (one screen: the arrangement and its line hidden).
        Era::Win98 => Layout {
            monitor: (du(o, 63, 14, 0, 0).x + 2, du(o, 63, 14, 0, 0).y + 2),
            display: Some((at(du(o, 7, 124, 238, 8)), at(du(o, 7, 134, 238, 16)))),
            colors_group: du(o, 7, 154, 115, 40),
            colors_label: "Colors",
            field: Rect::new(du(o, 13, 164, 0, 0).x, du(o, 13, 164, 0, 0).y, du(o, 0, 0, 103, 0).w, 21),
            spectrum: du(o, 13, 180, 103, 9),
            area_group: du(o, 129, 154, 115, 40),
            area_label: "Screen area",
            slider: du(o, 156, 164, 58, 15),
            less: at(du(o, 135, 164, 15, 8)),
            more: at(du(o, 219, 164, 21, 8)),
            pixels: du(o, 136, 182, 100, 10),
            font_group: None,
            font_field: None,
            font_note: None,
            check: Some((du(o, 7, 202, 160, 10), "Extend my Windows desktop onto this monitor.", true)),
            buttons: vec![(du(o, 192, 200, 52, 14), "A&dvanced...")],
        },
        // desk.cpl dialog 157 (one screen).
        Era::Win2000 => Layout {
            monitor: (du(o, 63, 7, 0, 0).x + 2, du(o, 63, 7, 0, 0).y + 2),
            display: Some((at(du(o, 7, 124, 238, 8)), at(du(o, 7, 134, 238, 16)))),
            colors_group: du(o, 7, 151, 115, 43),
            colors_label: "&Colors",
            field: Rect::new(du(o, 13, 161, 0, 0).x, du(o, 13, 161, 0, 0).y, du(o, 0, 0, 103, 0).w, 21),
            spectrum: du(o, 13, 179, 103, 9),
            area_group: du(o, 129, 151, 115, 43),
            area_label: "&Screen area",
            slider: du(o, 156, 161, 58, 17),
            less: at(du(o, 135, 161, 15, 8)),
            more: at(du(o, 219, 161, 21, 8)),
            pixels: du(o, 136, 181, 100, 10),
            font_group: None,
            font_field: None,
            font_note: None,
            check: None,
            buttons: vec![(du(o, 128, 200, 56, 14), "&Troubleshoot..."), (du(o, 188, 200, 56, 14), "Ad&vanced...")],
        },
    }
}

/// The line under "Display:": the monitor and the adapter as the Reference PC named them
/// (PROVISIONAL: the PCs' own; Bevel95 does not read the person's).
fn display_line(era: Era) -> &'static str {
    if era == Era::Win2000 { "Default Monitor on VBE Miniport" } else { "QEMU Monitor on QEMU STD VGA PCI Adapter" }
}

/// Grayed words: etched, as Windows drew a disabled control's text.
fn grayed(fb: &mut Framebuffer, theme: &Theme, font: &Font, (x, y): (i32, i32), text: &str, keys: bool) {
    let c = &theme.colors;
    font.draw_label(fb, (x + 1, y + 1), text, i32::MAX, c.etch, keys);
    font.draw_label(fb, (x, y), text, i32::MAX, c.shadow, keys);
}

/// The slider grayed: its sunken channel, its thumb (the face dotted with the highlight, as
/// Windows drew a disabled thumb; PROVISIONAL: no grayed slider was captured), 2000's ticks below.
/// Where the thumb stands: at the PC's (the second of its sizes).
fn slider(fb: &mut Framebuffer, theme: &Theme, era: Era, r: Rect) {
    let c = &theme.colors;
    let channel = Rect::new(r.x + 8, r.y + 9, 71, 4);
    fb.frame(channel, c.shadow, c.highlight);
    fb.frame(channel.inset(1, 1, 1, 1), c.dark_shadow, c.light);
    let (tx, ty) = (r.x + if era == Era::Win2000 { 12 } else { 13 }, r.y + 2);
    // The thumb: 11 wide, its body 16 rows, then its point down.
    for row in 0..21 {
        let (lead, w) = if row < 16 { (0, 11) } else { (row - 15, 11 - 2 * (row - 15)) };
        let y = ty + row;
        let x0 = tx + lead;
        if row == 20 {
            fb.set(tx + 5, y, c.dark_shadow);
            continue;
        }
        for i in 0..w {
            let x = x0 + i;
            let color = if row == 0 {
                if i == w - 1 { c.dark_shadow } else { c.highlight }
            } else if i == w - 1 {
                c.dark_shadow
            } else if i == w - 2 {
                c.shadow
            } else if i == 0 {
                c.highlight
            } else if i == 1 || row == 1 {
                c.light
            } else if (x + y) % 2 == 0 {
                c.highlight
            } else {
                c.face
            };
            fb.set(x, y, color);
        }
    }
    if era == Era::Win2000 {
        // Eighteen ticks under it, the two ends a row longer (the Reference PC: its 18 sizes).
        for i in 0..18 {
            let x = r.x + 13 + (i * 60 + 8) / 17;
            let h = if i == 0 || i == 17 { 4 } else { 3 };
            fb.vline(x, r.y + 24, h, c.text);
        }
    }
}

/// The colour bar: the sunken line and the bar's row 13 times, in the screen's colours.
fn spectrum(fb: &mut Framebuffer, theme: &Theme, era: Era, r: Rect) {
    let c = &theme.colors;
    fb.frame(r, c.shadow, c.highlight);
    let bytes = if era == Era::Win2000 { SPECTRUM_2000 } else { SPECTRUM_9X };
    let row: Vec<u32> = bytes.chunks(3).map(|p| 0xFF00_0000 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])).collect();
    let (w, h) = (row.len() as i32, r.h - 2);
    let icon = crate::fb::Icon { width: w, height: h, pixels: (0..h).flat_map(|_| row.iter().copied()).collect() };
    let shown = crate::colors16::shown(theme, &icon);
    fb.draw_icon(&shown, r.x + 1, r.y + 1);
}

/// Paints the page under the tabs (the colours' list's field is the form's: `paint_field`).
#[allow(clippy::too_many_arguments)]
pub fn paint(fb: &mut Framebuffer, theme: &Theme, font: &Font, era: Era, screen: (i32, i32), keys: bool) {
    let c = &theme.colors;
    let l = layout(era);
    crate::display::paint_monitor_layer(fb, theme, l.monitor.0, l.monitor.1, &crate::display::Choice::plain(), None);
    if let Some((label, line)) = l.display {
        grayed(fb, theme, font, label, "Display:", keys);
        grayed(fb, theme, font, line, display_line(era), keys);
    }
    let group = |fb: &mut Framebuffer, r: Rect, label: &str| group_box(fb, c, font, Rect::new(r.x, r.y + 6, r.w, r.h - 6), label, keys);
    group(fb, l.colors_group, l.colors_label);
    group(fb, l.area_group, l.area_label);
    spectrum(fb, theme, era, l.spectrum);
    slider(fb, theme, era, l.slider);
    grayed(fb, theme, font, l.less, "Less", keys);
    grayed(fb, theme, font, l.more, "More", keys);
    let words = format!("{} by {} pixels", screen.0, screen.1);
    let x = l.pixels.x + (l.pixels.w - font.measure(&words)) / 2;
    grayed(fb, theme, font, (x, l.pixels.y), &words, keys);
    if let Some(r) = l.font_group {
        group(fb, r, "&Font size");
    }
    if let Some(r) = l.font_field {
        grayed_combo(fb, theme, font, r, "Small Fonts");
    }
    if let Some(at) = l.font_note {
        grayed(fb, theme, font, at, "Normal size (96 dpi)", keys);
    }
    if let Some((r, label, ticked)) = l.check {
        grayed_check(fb, theme, font, r, label, ticked, keys);
    }
    for (r, label) in &l.buttons {
        dialog::push_button(fb, theme, font, *r, label, false, false, false, false, keys);
    }
}

/// The colours' list's closed field: the chosen mode, highlighted while it has the keyboard (and is
/// closed), its arrow pressed while held.
#[allow(clippy::too_many_arguments)]
pub fn paint_field(fb: &mut Framebuffer, theme: &Theme, font: &Font, r: Rect, text: &str, focused: bool, held: bool, keys: bool) {
    let c = &theme.colors;
    let field = dialog::well(fb, r, c);
    let item = Rect::new(field.x + 1, field.y + 1, field.w - 2 - 16, field.h - 2);
    let ink = if focused {
        fb.fill(item, c.menu_highlight);
        c.menu_highlight_text
    } else {
        c.text
    };
    font.draw(fb, item.x + 1, item.y + 1, text, ink);
    if focused && keys {
        // As the Background page's Display list: dots with black between (the Reference PCs).
        crate::display::form::combo_focus(fb, theme, item);
    }
    dialog::drop_down(fb, Rect::new(field.right() - 16, field.y, 16, field.h), c, held);
}

/// The open list's frame under the field.
pub fn drop_frame(era: Era) -> Rect {
    let f = layout(era).field;
    Rect::new(f.x, f.bottom(), f.w, MODES.len() as i32 * 13 + 2)
}

/// The open list: white, its rows 13 high, the highlighted one in the selection colour with its
/// focus dots.
pub fn paint_drop(fb: &mut Framebuffer, theme: &Theme, font: &Font, era: Era, hover: usize) {
    let c = &theme.colors;
    let frame = drop_frame(era);
    fb.fill(frame, rgb(0xFFFFFF));
    fb.frame(frame, c.text, c.text);
    for (i, &d) in MODES.iter().enumerate() {
        let row = Rect::new(frame.x + 1, frame.y + 1 + 13 * i as i32, frame.w - 2, 13);
        let ink = if i == hover {
            fb.fill(row, c.menu_highlight);
            c.menu_highlight_text
        } else {
            c.text
        };
        font.draw(fb, row.x + 2, row.y, mode_name(era, d), ink);
        if i == hover {
            crate::display::form::focus_dots(fb, theme, row, (row.x, row.y));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts measured off the Reference PCs' captures and the templates agree where both say.
    #[test]
    fn the_templates_land_where_the_pcs_drew_them() {
        // 2000 (window at 0, 0): the Colors group's frame from y 302, the list's field at 33, 313,
        // the bar's line at 33, 342, Troubleshoot... and Advanced... at 205 and 295, y 376.
        let l = layout(Era::Win2000);
        assert_eq!((l.colors_group.x, l.colors_group.y + 6, l.colors_group.w), (24, 302, 173));
        assert_eq!(l.field, Rect::new(33, 313, 155, 21));
        assert_eq!(l.spectrum, Rect::new(33, 342, 155, 15));
        assert_eq!(l.buttons.iter().map(|b| (b.0.x, b.0.y, b.0.w, b.0.h)).collect::<Vec<_>>(), [(205, 376, 84, 23), (295, 376, 84, 23)]);
        assert_eq!(l.monitor, (110, 64));
        // 98 (window at 110, 110): the group's frame from 307, the field at 318, the bar at 344.
        let l = layout(Era::Win98);
        assert_eq!((l.colors_group.y + 6, l.field.y, l.spectrum.y), (307, 318, 344));
        assert_eq!(l.buttons[0].0, Rect::new(301, 376, 78, 23));
        assert_eq!(l.monitor, (110, 76));
    }

    #[test]
    fn each_look_names_the_modes_in_its_own_words() {
        assert_eq!(MODES.map(|d| mode_name(Era::Win2000, d)), ["16 Colors", "256 Colors", "True Color (32 bit)"]);
        assert_eq!(MODES.map(|d| mode_name(Era::Win98, d)), ["16 Color", "256 Color", "True Color (32 bit)"]);
        assert_eq!(MODES.map(|d| mode_name(Era::Win95, d)), ["16 Color", "256 Color", "True Color (32 bit)"]);
        assert_eq!(SPECTRUM_9X.len(), 153 * 3);
        assert_eq!(SPECTRUM_2000.len(), 153 * 3);
    }
}
