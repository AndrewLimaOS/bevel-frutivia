//! The top of Windows XP's folder window (XP folder windows, step 2; `explorer::Chrome` with `xp`):
//! the rebar with its three bands as the owner's XP drew them (Luna blue, toolbars locked,
//! `private/probes/xp-folders/notes.md`, sections 2 to 4; docs/theme-spec.md, "XP folder window").
//!
//! - The rebar is one picture (luna's ToolbarBackground) stretched over all three bands, 86 rows:
//!   the menu band (22 rows), a D8D2BD and a white line, the Standard Buttons band (38 rows), the
//!   two lines again, the Address band (22 rows). The file area begins right under it.
//! - The menu band's titles are flat: a 316AC5 box with white letters under the pointer or open.
//!   At the band's right end, after a D8D2BD line, a white box with XP's flag (shell32 240's first
//!   frame).
//! - The Standard Buttons: Back (with its name) and Forward with their arrows, Up | Search and
//!   Folders (with their names) | Views (all one drop-down). Pictures shell32 214 (normal) and 215
//!   (under the pointer, pressed, pushed in: moved one pixel down and right then); frames luna's
//!   Toolbar.Button, ToolbarButtonsSplit and ToolbarButtonsSplitDropdown. A grayed picture is the
//!   picture's luminance at 55 % of its alpha (fitted on the owner's XP's grayed Back and Forward:
//!   comctl32 makes it, no bitmap of its own; PROVISIONAL), its name etched (white, then ACA899).
//!   Above size 1 in the upscaled way Search's picture (all its states) is XP's own larger picture
//!   of the same drawing (`tool_native`: shell32 23's 32 and 48 by the Start menu icons' rule); the
//!   other five have none in XP's files and stay enlarged.
//! - The Address band: "Address" in 7F7C73, the combo box with a 7F9DB9 border and luna's
//!   ComboButton, the place's picture and text, then Go (shell32 230, 231 under the pointer).
//!
//! The window's contents are laid out for the classic frame (`luna`): every rectangle here is in
//! the classic picture's coordinates, the rebar starting where 2000's does (one row under the
//! classic caption), which is XP's row 30 once the frame has moved the picture down.

use super::explorer::{AddressLook, Button, Chrome, State, Tool};
use crate::art::Look;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::{Font, Fonts};
use crate::theme::Theme;

/// The bands' heights and the two lines between them.
pub const MENU_H: i32 = 22;
pub const TOOLS_H: i32 = 38;
pub const ADDRESS_H: i32 = 22;
const LINES: i32 = 2;
/// The whole rebar: 86 rows.
pub const REBAR_H: i32 = MENU_H + LINES + TOOLS_H + LINES + ADDRESS_H;

/// XP's colours (the survey's).
const LINE_DARK: u32 = 0xFFD8_D2BD;
const WHITE: u32 = 0xFFFF_FFFF;
const BLACK: u32 = 0xFF00_0000;
pub const HOT: u32 = 0xFF31_6AC5;
const GRAY_TEXT: u32 = 0xFFAC_A899;
const LABEL: u32 = 0xFF7F_7C73;
const SEPARATOR: u32 = 0xFFCA_C6AF;
const COMBO_BORDER: u32 = 0xFF7F_9DB9;

/// The menu titles: from 2 inside the frame, each its name plus 8 on either side, 19 rows from the
/// band's second row; the name's letters 4 rows down.
const TITLES_X: i32 = 2;
const TITLE_PAD: i32 = 8;
const TITLE_H: i32 = 19;
/// The flag's box at the menu band's end (39 wide, after its line), the flag 9 into it.
const THROBBER_W: i32 = 39;
const FLAG_X: i32 = 9;
/// The toolbar's buttons from 5 inside the frame; pictures 7 rows down, names 12, the split
/// arrows' triangle 17 (the owner's XP).
const TOOLS_X: i32 = 5;
const PICTURE_Y: i32 = 7;
const NAME_Y: i32 = 12;
const GLYPH_Y: i32 = 17;
/// A button with only a picture is 32 wide (Forward 38, its picture 8 in); a split button's arrow part 11 and 2 more after it; a
/// separator 6 with its line 2 in.
const PLAIN_W: i32 = 32;
const ARROW_W: i32 = 11;
const SEPARATOR_W: i32 = 6;
/// Go: 51 wide at the band's end, 4 inside the frame.
const GO_W: i32 = 51;

/// XP's Standard Buttons in order (`None`: a separator).
pub const TOOLBAR: &[Option<Tool>] =
    &[Some(Tool::Back), Some(Tool::Forward), Some(Tool::Up), None, Some(Tool::Search), Some(Tool::Folders), None, Some(Tool::Views)];

fn has_name(tool: Tool) -> bool {
    matches!(tool, Tool::Back | Tool::Search | Tool::Folders)
}

/// A button's width and its arrow's.
fn button_size(tool: Tool, font: &Font) -> (i32, Option<i32>) {
    match tool {
        // Back: its picture 4 in, its name 32 in, 7 after the name (61 wide on the owner's XP).
        Tool::Back => (32 + font.measure("Back") + 7, Some(ARROW_W)),
        Tool::Forward => (38, Some(ARROW_W)),
        // Search 72, Folders 74: the picture 3 in, the name 31 in, 8 after it.
        Tool::Search | Tool::Folders => (30 + font.measure(tool.label()) + 9, None),
        // Views: the picture and the black arrow, 39.
        Tool::Views => (39, None),
        _ => (PLAIN_W, None),
    }
}

/// Where a button's picture and name go, from its left edge.
fn picture_x(tool: Tool) -> i32 {
    match tool {
        Tool::Search | Tool::Folders => 3,
        Tool::Forward => 8,
        _ => 4,
    }
}

fn name_x(tool: Tool) -> i32 {
    if tool == Tool::Back { 32 } else { 31 }
}

/// Lays XP's top out for a window `width` wide with a frame of `frame` pixels (classic picture's
/// coordinates); `above`, `after_menu`: a tab row above the rebar or under the menu band.
pub fn layout(width: i32, frame: i32, font: &Font, titles: &[&str], above: i32, after_menu: i32) -> Chrome {
    let f = frame;
    let right = width - f;
    let top = f + crate::window::CAPTION_H + 1 + above;
    let menu_band = Rect::new(f, top, width - 2 * f, MENU_H);
    let tool_band = Rect::new(f, menu_band.bottom() + LINES + after_menu, menu_band.w, TOOLS_H);
    let address_band = Rect::new(f, tool_band.bottom() + LINES, menu_band.w, ADDRESS_H);
    let rebar = Rect::new(f, top, menu_band.w, address_band.bottom() - top);
    let throbber = Rect::new(right - THROBBER_W, menu_band.y, THROBBER_W, MENU_H);
    let mut x = f + TITLES_X;
    let mut title_rects = Vec::new();
    for t in titles {
        let w = font.measure_label(t) + 2 * TITLE_PAD;
        title_rects.push(Rect::new(x, menu_band.y + 1, w, TITLE_H));
        x += w;
    }
    let mut x = f + TOOLS_X;
    let mut buttons = Vec::new();
    let mut separators = Vec::new();
    for slot in TOOLBAR {
        match slot {
            None => {
                separators.push(Rect::new(x, tool_band.y, SEPARATOR_W, tool_band.h));
                x += SEPARATOR_W;
            }
            Some(tool) => {
                let (w, arrow) = button_size(*tool, font);
                let main = Rect::new(x, tool_band.y, w, tool_band.h);
                x += w;
                let arrow = arrow.map(|aw| {
                    let r = Rect::new(x, tool_band.y, aw, tool_band.h);
                    // (PROVISIONAL: Back and Forward were grayed in every capture, their frames
                    // never seen; these boxes put the pictures and arrows where XP drew them.)
                    x += aw + 2;
                    r
                });
                buttons.push(Button { tool: *tool, main, arrow });
            }
        }
    }
    let label_at = (f + 6, address_band.y + 4);
    let combo_x = label_at.0 + font.measure("Address") + 4;
    let go = Rect::new(right - 4 - GO_W, address_band.y, GO_W, ADDRESS_H);
    let combo = Rect::new(combo_x, address_band.y, (go.x - 2 - combo_x).max(24), ADDRESS_H);
    let combo_button = Rect::new(combo.right() - 2 - 15, combo.y + 2, 15, combo.h - 4);
    Chrome {
        rebar,
        menu_band,
        tool_band,
        address_band,
        throbber,
        titles: title_rects,
        buttons,
        separators,
        label_at,
        combo,
        combo_button,
        go: Some(go),
        browser: false,
        links: None,
        xp: true,
    }
}

// Luna's and shell32's pictures (bevel-art `xp/folder-...`), looked up while the program is built.
const REBAR_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 320 * 13 * 4 }>("xp/folder-rebar", Look::WinXp);
const BUTTON_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 20 * 138 * 4 }>("xp/folder-button", Look::WinXp);
const SPLIT_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 24 * 138 * 4 }>("xp/folder-split", Look::WinXp);
const DROPDOWN_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 11 * 138 * 4 }>("xp/folder-split-dropdown", Look::WinXp);
const GLYPH_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 5 * 18 * 4 }>("xp/folder-split-glyph", Look::WinXp);
const TOOLS_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 24 * 288 * 4 }>("xp/folder-tools", Look::WinXp);
const GO_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 20 * 40 * 4 }>("xp/folder-go", Look::WinXp);
const THROBBER_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 22 * 22 * 4 }>("xp/folder-throbber", Look::WinXp);
const COMBO_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 15 * 64 * 4 }>("xp/folder-combo-button", Look::WinXp);
const COMBO_GLYPH_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 10 * 28 * 4 }>("xp/folder-combo-glyph", Look::WinXp);

/// A part of the rebar, for the larger masters (`luna::master`'s way: one lookup, `master`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Rebar,
    Button,
    Split,
    Dropdown,
    Glyph,
    Tools,
    Go,
    Throbber,
    Combo,
    ComboGlyph,
}

/// The 1x picture of a part (straight alpha, as stored).
pub fn picture(part: Part) -> Icon {
    let (bytes, w): (crate::art::Pic, i32) = match part {
        Part::Rebar => (REBAR_PIC, 320),
        Part::Button => (BUTTON_PIC, 20),
        Part::Split => (SPLIT_PIC, 24),
        Part::Dropdown => (DROPDOWN_PIC, 11),
        Part::Glyph => (GLYPH_PIC, 5),
        Part::Tools => (TOOLS_PIC, 24),
        Part::Go => (GO_PIC, 20),
        Part::Throbber => (THROBBER_PIC, 22),
        Part::Combo => (COMBO_PIC, 15),
        Part::ComboGlyph => (COMBO_GLYPH_PIC, 10),
    };
    crate::luna::icon_of(bytes, w)
}

/// Lays a rebar part at 1x, noted for its larger master above size 1 (`luna::lay_part`; THE one
/// lookup is `luna::master`).
fn lay(fb: &mut Framebuffer, part: Part, states: i32, state: i32, margins: (i32, i32, i32, i32), r: Rect) {
    crate::luna::lay_part(fb, crate::luna::Part::Folder(part), &picture(part), states, state, margins, r);
}

/// The cell of a toolbar picture in the strip `Part::Tools` (`hot`: shell32 215's).
fn tool_cell(tool: Tool, hot: bool) -> Option<i32> {
    let k = match tool {
        Tool::Back => 0,
        Tool::Forward => 1,
        Tool::Up => 2,
        Tool::Search => 3,
        Tool::Folders => 4,
        Tool::Views => 5,
        _ => return None,
    };
    Some(k + if hot { 6 } else { 0 })
}

/// The strip of toolbar pictures with its grayed cells after it (`Part::Tools`' 12 cells, then each
/// of them grayed, `grayed`): 24 states, so that a grayed picture is laid, and noted, as the others.
fn tools_with_grayed() -> Icon {
    let all = picture(Part::Tools);
    let gray = grayed(&all);
    let mut pixels = all.pixels;
    pixels.extend(gray.pixels);
    Icon { width: 24, height: 24 * 24, pixels }
}

/// Search's picture above size 1 in the upscaled way is drawn from XP's own icon of the same drawing,
/// shell32 23 (the Start menu's Search, `xp4/icon/search-*`): the toolbar's 24 (shell32 214's cell)
/// is that magnifier without the icon's soft shadow, sitting one row lower (`private/probes/
/// xp-toolbar-20261208`: the icon's 32 shrunk to 24 comes as near the cell as XP's own sizes of one
/// icon come to each other). Off: Search stays the 1x picture enlarged, as the other five.
pub const SEARCH_FROM_ICON: bool = true;
/// Where the icon's drawing sits against the toolbar cell's, in 1x pixels (measured: best at one row
/// down, for the 32 and the 48 alike).
const SEARCH_NUDGE: (i32, i32) = (0, 1);
/// The icon's native sizes above the toolbar's 24 (`xp4::from_natives`' rule: every final size
/// above size 1 is above 24).
const SEARCH_32: crate::art::Pic = crate::art::pic_exactly::<{ 32 * 32 * 4 }>("xp4/icon/search-32", Look::WinXp);
const SEARCH_48: crate::art::Pic = crate::art::pic_exactly::<{ 48 * 48 * 4 }>("xp4/icon/search-48", Look::WinXp);

/// Whether XP supplies a larger picture for this cell, without opening the picture.
pub(crate) fn has_tool_native(state: i32) -> bool {
    SEARCH_FROM_ICON && (0..24).contains(&state) && state % 6 == 3
}

/// The toolbar picture of state `state` of `tools_with_grayed` (0..5 normal, 6..11 lit, 12..23 the
/// same grayed) at `n` square, drawn from XP's larger pictures of the same drawing, and where it sits
/// against the 1x box (1x pixels); `None` where XP has no larger picture of it (Back, Forward, Up,
/// Folders, Views: they stay enlarged). Lit: the native picture changed as XP's 1x lit picture changes
/// the plain one (`xp4::hot_from`: shell32 215 is 214 recoloured, same outline); grayed: the picture
/// at its size grayed by `grayed`, as comctl32 grays the picture it is given.
pub fn tool_native(state: i32, n: i32) -> Option<(Icon, (i32, i32))> {
    if !has_tool_native(state) || n <= 0 {
        return None;
    }
    let sizes = [32, 48];
    let natives: [&[u8]; 2] = [&SEARCH_32, &SEARCH_48];
    let i = crate::xp4::native_for(&sizes, n);
    let native = crate::luna::icon_of(natives[i], sizes[i]);
    let native = if state % 12 >= 6 {
        crate::xp4::hot_from(&native, &tool_picture(Tool::Search, false)?, &tool_picture(Tool::Search, true)?)
    } else {
        native
    };
    let at = crate::xp4::resample(&native, n, n);
    Some((if state >= 12 { grayed(&at) } else { at }, SEARCH_NUDGE))
}

/// One of the 24-pixel toolbar pictures (`hot`: shell32 215's).
fn tool_picture(tool: Tool, hot: bool) -> Option<Icon> {
    let k = match tool {
        Tool::Back => 0,
        Tool::Forward => 1,
        Tool::Up => 2,
        Tool::Search => 3,
        Tool::Folders => 4,
        Tool::Views => 5,
        _ => return None,
    } + if hot { 6 } else { 0 };
    let all = picture(Part::Tools);
    let n = (24 * 24) as usize;
    Some(Icon { width: 24, height: 24, pixels: all.pixels[k * n..(k + 1) * n].to_vec() })
}

/// A grayed toolbar picture: each pixel its luminance at 55 % of its alpha (fitted on the owner's XP;
/// PROVISIONAL, comctl32's own rule is not known exactly).
pub fn grayed(icon: &Icon) -> Icon {
    let pixels = icon
        .pixels
        .iter()
        .map(|&p| {
            let (r, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
            let l = (299 * r + 587 * g + 114 * b + 500) / 1000;
            let a = ((p >> 24) * 141 + 127) / 255;
            (a << 24) | (l << 16) | (l << 8) | l
        })
        .collect();
    Icon { width: icon.width, height: icon.height, pixels }
}

/// A toolbar frame's state: 0 normal (nothing drawn), 1 hot, 2 pressed, 4 checked, 5 hot and checked.
fn frame_state(hot: bool, pressed: bool, checked: bool) -> Option<i32> {
    match (pressed, checked, hot) {
        (true, _, _) => Some(2),
        (false, true, true) => Some(5),
        (false, true, false) => Some(4),
        (false, false, true) => Some(1),
        _ => None,
    }
}

/// Paints XP's rebar and its bands (the address bar's own contents come after, `paint_address`).
pub fn paint(fb: &mut Framebuffer, fonts: &Fonts, ch: &Chrome, titles: &[&str], s: &State) {
    let r = ch.rebar;
    lay(fb, Part::Rebar, 1, 0, (0, 0, 0, 4), r);
    for band in [ch.menu_band, ch.tool_band] {
        fb.hline(r.x, band.bottom(), r.w, LINE_DARK);
        fb.hline(r.x, band.bottom() + 1, r.w, WHITE);
    }
    // The flag in its white box, after a line.
    let t = ch.throbber;
    fb.vline(t.x - 1, t.y, t.h, LINE_DARK);
    fb.fill(t, WHITE);
    lay(fb, Part::Throbber, 1, 0, (0, 0, 0, 0), Rect::new(t.x + FLAG_X, t.y, 22, 22));
    // The menu titles, cut off before the flag's line.
    let font = fonts.regular;
    let mb = ch.menu_band;
    let mut band = Framebuffer::new((t.x - 1 - mb.x).max(0), mb.h, 0);
    band.blit_part(fb, Rect::new(mb.x, mb.y, band.width, band.height), 0, 0);
    for (i, (label, rect)) in titles.iter().zip(&ch.titles).enumerate() {
        let lit = s.chosen_title == Some(i) || s.hot_title == Some(i);
        let local = Rect::new(rect.x - mb.x, rect.y - mb.y, rect.w, rect.h);
        if lit {
            band.fill(local, HOT);
        }
        let color = if lit { WHITE } else { BLACK };
        font.draw_label(&mut band, (local.x + TITLE_PAD, local.y + 3), label, i32::MAX, color, s.show_keys);
    }
    fb.blit(&band, mb.x, mb.y);
    // The Standard Buttons.
    let tb = ch.tool_band;
    for sep in &ch.separators {
        fb.vline(sep.x + 2, tb.y + 2, tb.h - 3, SEPARATOR);
    }
    for b in &ch.buttons {
        let grayed = s.grayed.contains(&b.tool);
        let hot = !grayed && s.hot_tool.is_some_and(|(t, _)| t == b.tool);
        let pressed = !grayed && s.pressed_tool == Some(b.tool);
        let open = s.open_list == Some(b.tool);
        let checked = s.checked.contains(&b.tool);
        match b.arrow {
            Some(a) => {
                if let Some(st) = frame_state(hot || open, pressed, checked) {
                    lay(fb, Part::Split, 6, st, (4, 2, 4, 4), b.main);
                }
                if let Some(st) = frame_state(hot || pressed, open, false) {
                    lay(fb, Part::Dropdown, 6, st, (2, 4, 4, 4), a);
                }
                let shift = i32::from(open);
                let glyph = if grayed { 3 } else { 0 };
                lay(fb, Part::Glyph, 6, glyph, (0, 0, 0, 0), Rect::new(a.x + 3 + shift, a.y + GLYPH_Y + shift, 5, 3));
            }
            None => {
                if let Some(st) = frame_state(hot, pressed || open, checked) {
                    lay(fb, Part::Button, 6, st, (4, 4, 4, 4), b.main);
                }
            }
        }
        let shift = i32::from(pressed || checked || (open && b.arrow.is_none()));
        let lit = hot || pressed || checked || open;
        if let Some(k) = tool_cell(b.tool, lit) {
            let at = Rect::new(b.main.x + picture_x(b.tool) + shift, b.main.y + PICTURE_Y + shift, 24, 24);
            // (the same pixels, laid from the strip of pictures so that a larger picture can stand
            // in above size 1: `tool_native`; a grayed one from the strip with its grayed cells)
            if grayed {
                crate::luna::lay_part(fb, crate::luna::Part::Folder(Part::Tools), &tools_with_grayed(), 24, 12 + k, (0, 0, 0, 0), at);
            } else {
                lay(fb, Part::Tools, 12, k, (0, 0, 0, 0), at);
            }
        }
        if b.tool == Tool::Views {
            // The black arrow of a button that is all one drop-down.
            for row in 0..3 {
                fb.hline(b.main.x + 30 + row + shift, b.main.y + 18 + row + shift, 5 - 2 * row, BLACK);
            }
        }
        if has_name(b.tool) {
            let (x, y) = (b.main.x + name_x(b.tool), b.main.y + NAME_Y);
            if grayed {
                font.draw(fb, x + 1, y + 1, b.tool.label(), WHITE);
                font.draw(fb, x, y, b.tool.label(), GRAY_TEXT);
            } else {
                // Held down the name turns white (luna's pressed text, `folder-toolbar-pressed-folders`).
                font.draw(fb, x + shift, y + shift, b.tool.label(), if pressed { WHITE } else { BLACK });
            }
        }
    }
    // The Address band's name and Go.
    font.draw_label(fb, ch.label_at, "A&ddress", i32::MAX, LABEL, s.show_keys);
    if let Some(g) = ch.go {
        let lit = s.hot_go || s.pressed_go;
        if let Some(st) = frame_state(s.hot_go, s.pressed_go, false) {
            lay(fb, Part::Button, 6, st, (4, 4, 4, 4), g);
        }
        let shift = i32::from(s.pressed_go);
        lay(fb, Part::Go, 2, i32::from(lit), (0, 0, 0, 0), Rect::new(g.x + 3 + shift, g.y + 1 + shift, 20, 20));
        font.draw(fb, g.x + 27 + shift, g.y + 4 + shift, "Go", BLACK);
    }
}

/// XP's address box: the 7F9DB9 border, white inside, the place's picture and text (selected
/// while the field has the keyboard), the caret, and luna's arrow button (pressed while the list
/// is open).
pub fn paint_address(fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, ch: &Chrome, a: &AddressLook) {
    let _ = theme;
    let combo = ch.combo;
    fb.fill(combo, WHITE);
    fb.frame(combo, COMBO_BORDER, COMBO_BORDER);
    let inside = ch.combo_inside();
    let font = fonts.regular;
    let text_clip = Rect::new(inside.x, inside.y, (ch.combo_button.x - inside.x).max(0), inside.h);
    let mut field = Framebuffer::new(text_clip.w, text_clip.h, WHITE);
    if let Some(icon) = a.icon {
        let (x, y) = ch.address_icon_at();
        // Above size 1 (upscaled) laid smooth from XP's larger picture.
        crate::luna::note_xp_icon(&field, (inside.x, inside.y), icon, x - inside.x, y - inside.y, |n| crate::xp_icons::bigger(icon, n));
        crate::xp::paint_part(&mut field, icon, 1, 0, (0, 0, 0, 0), Rect::new(x - inside.x, y - inside.y, icon.width, icon.height), false);
    }
    let (tx, ty) = ch.address_text_at();
    let (tx, ty) = (tx - inside.x, ty - inside.y);
    let mut text = Framebuffer::new((text_clip.w - tx).max(0), text_clip.h, WHITE);
    let sx = -a.scroll;
    font.draw(&mut text, sx, ty, a.text, BLACK);
    let width = |chars: usize| font.measure(&a.text.chars().take(chars).collect::<String>());
    if let Some((s, e)) = a.selection.filter(|(s, e)| s != e) {
        let (s, e) = (s.min(e), s.max(e));
        let (x0, x1) = (sx + width(s), sx + width(e));
        text.fill(Rect::new(x0, ty, x1 - x0, font.height), HOT);
        let chosen: String = a.text.chars().skip(s).take(e - s).collect();
        font.draw(&mut text, x0, ty, &chosen, WHITE);
    }
    if let Some(k) = a.caret {
        text.vline(sx + width(k), ty, font.height, BLACK);
    }
    field.blit(&text, tx, 0);
    fb.blit(&field, text_clip.x, text_clip.y);
    let b = ch.combo_button;
    let state = if a.list_open { 2 } else { 0 };
    lay(fb, Part::Combo, 4, state, (3, 3, 3, 3), b);
    lay(fb, Part::ComboGlyph, 4, state, (0, 0, 0, 0), Rect::new(b.x + 2, b.y + 5, 10, 7));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only Search has a larger picture of its own drawing (every state of it: plain, lit, grayed,
    /// grayed lit); Back, Forward, Up, Folders and Views have none and stay enlarged.
    #[test]
    fn only_search_is_drawn_from_xps_larger_pictures() {
        for state in 0..24 {
            let found = tool_native(state, 48).is_some();
            assert_eq!(found, state % 6 == 3, "state {state}");
        }
        assert!(tool_native(24, 48).is_none() && tool_native(-3, 48).is_none());
    }

    /// The kit's rule on Search's natives (shell32 23's 32 and 48): the 48 untouched at size 2, the
    /// 48 shrunk at 1.5 (36), the 32 shrunk at 1.25 (30), the 48 enlarged at 3 (72); placed one 1x
    /// row down.
    #[test]
    fn search_follows_the_kits_rule() {
        let n32 = crate::luna::icon_of(SEARCH_32, 32);
        let n48 = crate::luna::icon_of(SEARCH_48, 48);
        let at = |n: i32| tool_native(3, n).expect("Search").0;
        assert_eq!(at(48).pixels, n48.pixels);
        assert_eq!(at(36).pixels, crate::xp4::resample(&n48, 36, 36).pixels);
        assert_eq!(at(30).pixels, crate::xp4::resample(&n32, 30, 30).pixels);
        assert_eq!(at(72).pixels, crate::xp4::resample(&n48, 72, 72).pixels);
        assert_eq!(tool_native(3, 48).unwrap().1, (0, 1));
    }

    /// Lit: XP's lit 24 is its plain 24 recoloured (the same outline, darker); the larger picture
    /// changed the same way keeps its outline and is darker where it is opaque. Grayed: the picture at
    /// its size grayed as the 1x one is.
    #[test]
    fn search_lit_and_grayed_follow_the_1x_pictures() {
        let (plain, lit) = (tool_picture(Tool::Search, false).unwrap(), tool_picture(Tool::Search, true).unwrap());
        assert!(plain.pixels.iter().zip(&lit.pixels).all(|(a, b)| a >> 24 == b >> 24), "the 1x lit picture keeps the outline");
        let sum = |p: u32| (p & 255) + ((p >> 8) & 255) + ((p >> 16) & 255);
        let n = tool_native(3, 48).unwrap().0;
        let h = tool_native(9, 48).unwrap().0;
        assert!(n.pixels.iter().zip(&h.pixels).all(|(a, b)| a >> 24 == b >> 24), "the outline kept");
        let darker = n.pixels.iter().zip(&h.pixels).filter(|(a, b)| **a >> 24 == 255 && sum(**b) < sum(**a)).count();
        let lighter = n.pixels.iter().zip(&h.pixels).filter(|(a, b)| **a >> 24 == 255 && sum(**b) > sum(**a)).count();
        assert!(darker > 500 && lighter < darker / 10, "{darker} darker, {lighter} lighter");
        assert_eq!(tool_native(15, 48).unwrap().0.pixels, grayed(&n).pixels);
        assert_eq!(tool_native(21, 48).unwrap().0.pixels, grayed(&h).pixels);
        // The strip with its grayed cells: the 1x pictures as before.
        let ext = tools_with_grayed();
        for k in 0..12usize {
            let cell = |i: usize| ext.pixels[i * 576..(i + 1) * 576].to_vec();
            let one = picture(Part::Tools);
            assert_eq!(cell(k), one.pixels[k * 576..(k + 1) * 576].to_vec());
            assert_eq!(cell(12 + k), grayed(&Icon { width: 24, height: 24, pixels: cell(k) }).pixels);
        }
    }
}
