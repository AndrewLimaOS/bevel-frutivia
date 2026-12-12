//! Windows 7's Jump List, which a right-click on a slot of the bar opens under the 7 style's Aero
//! look, fading as Windows 7's: the entries Windows 7 gives every program, at the list's bottom: the program's
//! name (it starts again), "Pin this program to taskbar" or "Unpin this program from taskbar", and
//! with windows open "Close window" or "Close all windows".
//!
//! Measured on Windows 7 Ultimate SP1 in a virtual machine (2026-12-09) at 96 DPI (Internet Explorer
//! pinned, closed and open, Windows Media Player, Windows PowerShell) and at 120, 144, 168 and 192
//! DPI (Notepad, Windows Media Player, pinned shortcuts named with 53 and 80 characters); below, `q`
//! is the scale in quarters (4 at 96 DPI, 8 at 192):
//!
//! - **The face**: StartPanelPriv part 12 (779, 1x149, margins 9 above and below), its middle
//!   stretched at each row's centre (`menu::row_of`; exact on faces of 54, 76 and 128 rows), inside
//!   DWM's frame and shadow under Aero (`flyout`).
//! - **The entries**: `ROW_H` rows each, the first `FIRST_ROW` rows below the face's top, each next
//!   one half of `STEP2` further (rounded up), the last 6 above the face's bottom; under the pointer
//!   the Start menu's program row (795, state 2) from 7 columns in to 6 from the right, at every
//!   scale. The pictures 4 q square: the program's (the first entry's) 9 columns in, centred in the
//!   entry (rounded down); the others' (28 is 32 to the nearest pixel) 13 - q columns in and q / 2
//!   rows down the entry (rounded up). The letters (Segoe UI 9 pt, black, smoothed in grey as a layered window's
//!   are: `GREY`) from 15 + 4 q columns in, their cell 2 rows down the entry. The face 15 + 4 q + the
//!   longest line + 11 + 8 q wide (exact on 13 lists), and with DWM's frame at least 230 pixels of
//!   96 DPI (the fraction dropped: 269, 323, 378, 434 at 120..192 DPI). A line keeps 63 characters
//!   (`kept`).
//! - **Its place**: centred on the slot and 2 q rows above the bar, as the box of hidden icons
//!   (`overflow::place`, `overflow::aero_gap`).
//! - **Opening and closing**: the whole window fades in as it rises to its place from 5 q rows
//!   below, over 150 ms, quickly at first (`shown`: 1 - (1 - t)^2); closing, it fades out as it
//!   sinks, slowly at first (1 - t^2). Fitted on films of a frame every 20 to 40 ms: each frame is
//!   the window at one opacity `a`, 5 q (1 - a) rows low, rounded (exact on 14 frames at 96 DPI;
//!   40 (1 - a) at 192).
//!
//! PROVISIONAL: the Basic list (the box of hidden icons' one-pixel frame, no capture). Not shown: a
//! program's own lists (its Tasks, its recent files: Windows keeps them in undocumented files), the
//! keyboard in the list.

use super::{Dpi, flyout, menu, overflow};
use crate::art::Look;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Font;

const FACE: crate::art::Pic = crate::art::pic_exactly::<{ 149 * 4 }>("seven/jump-face-779-pm", Look::Win7);
const FACE_ROWS: i32 = 149;
const FACE_MARGIN: i32 = 9;
/// The entries' letters.
pub const TEXT: u32 = 0xFF00_0000;
/// How long the list takes to open, and to close.
pub const MOTION_MS: f32 = 150.0;
pub const PIN: &str = "Pin this program to taskbar";
pub const UNPIN: &str = "Unpin this program from taskbar";
pub const CLOSE_ONE: &str = "Close window";
pub const CLOSE_ALL: &str = "Close all windows";

/// One of a program's own items above its three tasks: its category's title, its words (none: a
/// separator), and whether it has a pin (Some: whether it is pinned).
pub type Listed<'a> = (&'a str, &'a str, Option<bool>);

/// Where everything of the list goes, from its window's top-left corner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JumpLayout {
    pub dpi: Dpi,
    pub width: i32,
    pub height: i32,
    /// The frame round the face: `flyout::border` under Aero, 1 under Basic.
    pub edge: i32,
    /// Each entry (where the pointer reaches it and its light), its picture, and where its letters
    /// start.
    pub rows: Vec<Rect>,
    pub icons: Vec<Rect>,
    pub text_x: i32,
    /// The program's own items come first among `rows` (a separator's row has no height: its
    /// line): how many, whether each is pinned, the pin on each pinnable one's right (it shows on
    /// the lit one), each category's title (where its letters' cell starts), and where the tasks'
    /// part starts below them (none without items).
    pub places: usize,
    pub pinned: Vec<bool>,
    pub pins: Vec<Option<Rect>>,
    pub titles: Vec<(String, i32, i32)>,
    pub tasks_top: Option<i32>,
}

/// An entry's rows, the first one's row in the face, and twice the step from one entry to the next
/// (Windows 7 steps by half rows, rounding each entry's place up), at 100..200% (measured).
const ROW_H: [i32; 5] = [20, 24, 29, 34, 36];
const FIRST_ROW: [i32; 5] = [6, 5, 5, 5, 5];
const STEP2: [i32; 5] = [44, 53, 63, 73, 77];
/// A category title's letters' cell, from its row's top and from the face's left (the capitals'
/// ink from face column 8 or 9, their tops 7 rows under the title's row at 96 DPI; 192 not measured).
const TITLE_CELL: [i32; 5] = [3, 4, 5, 6, 7];
const TITLE_X: [i32; 5] = [7, 7, 8, 8, 9];

/// The part of a line Windows 7 keeps: its first 63 characters; when it cut more, it draws "..."
/// after them, past the width it gave them (names of 80 characters at 144 and 192 DPI).
fn kept(line: &str) -> (&str, bool) {
    match line.char_indices().nth(63) {
        Some((i, _)) => (&line[..i], true),
        None => (line, false),
    }
}

/// The list of entries `lines` at `dpi`, inside a frame of `edge` pixels each side.
pub fn layout(dpi: Dpi, lines: &[&str], edge: i32) -> JumpLayout {
    layout_with(dpi, &[], lines, edge)
}

/// The list of `places` under their categories' titles (in the categories' order), then of the
/// tasks `lines`, at `dpi`, inside a frame of `edge` pixels each side.
pub fn layout_with(dpi: Dpi, places: &[Listed], lines: &[&str], edge: i32) -> JumpLayout {
    let q = dpi.quarters();
    let font = dpi.letters(false);
    // Only the tasks widen the list: a place's name is cut before its pin.
    let longest = lines.iter().map(|t| font.measure(kept(t).0)).max().unwrap_or(0);
    let text_x = 15 + 4 * q;
    let pin_w = (27 * q + 1) / 4;
    // At least 230 pixels of 96 DPI wide with DWM's frame, the fraction dropped.
    let face_w = (text_x + longest + 11 + 8 * q).max(230 * q / 4 - 2 * flyout::border(dpi));
    let (row_h, first, step2) = (dpi.measured(ROW_H), dpi.measured(FIRST_ROW), dpi.measured(STEP2));
    let n = lines.len() as i32;
    // Measured at 96 to 168 DPI: a title from face row 1, or from the place above's bottom; its first
    // place 6 + 5q under it; places and tasks half of `step2` apart, rounded down; the tasks' part 15
    // under the last place, its first task 5q - 9 under that; 9 rows under the last task.
    let (mut rows, mut titles, mut y) = (Vec::new(), Vec::new(), 1);
    let row = |y: i32, h: i32| Rect::new(edge + 7, edge + y, face_w - 13, h);
    for (k, &(title, name, _)) in places.iter().enumerate() {
        if k == 0 || places[k - 1].0 != title {
            titles.push((title.to_string(), edge + dpi.measured(TITLE_X), edge + y + dpi.measured(TITLE_CELL)));
            y += 6 + 5 * q;
        } else {
            y += step2 / 2 - row_h;
        }
        if name.is_empty() {
            // PROVISIONAL until measured: a separator, 2 q rows with its line in the middle.
            rows.push(row(y + q, 0));
            y += 2 * q - (step2 / 2 - row_h);
        } else {
            rows.push(row(y, row_h));
            y += row_h;
        }
    }
    let tasks_top = (!places.is_empty()).then_some(y + 15);
    let (base, pitch) = tasks_top.map_or((first, None), |t| (t + 5 * q - 9, Some(step2 / 2)));
    rows.extend((0..n).map(|i| row(base + pitch.map_or((i * step2 + 1) / 2, |p| i * p), row_h)));
    let face_h = rows.last().map_or(first + row_h, |r| r.y - edge + row_h) + if places.is_empty() { 6 } else { 9 };
    let icon = dpi.tray_icon();
    let program = places.len();
    let icons = rows
        .iter()
        .enumerate()
        .map(|(i, r)| if i == program { Rect::new(edge + 9, r.y + (row_h - icon) / 2, icon, icon) } else { Rect::new(edge + 13 - q, r.y + (q + 1) / 2, icon, icon) })
        .collect();
    let pins = rows[..program].iter().zip(places).map(|(r, p)| p.2.and(Some(Rect::new(r.right() - pin_w, r.y, pin_w, r.h)))).collect();
    JumpLayout {
        dpi,
        width: face_w + 2 * edge,
        height: face_h + 2 * edge,
        edge,
        rows,
        icons,
        text_x: edge + text_x,
        places: program,
        pinned: places.iter().map(|p| p.2 == Some(true)).collect(),
        pins,
        titles,
        tasks_top: tasks_top.map(|t| edge + t),
    }
}

/// The place whose pin is under the point (x, y) of the list's window.
pub fn pin_at(l: &JumpLayout, x: i32, y: i32) -> Option<usize> {
    l.pins.iter().position(|r| r.is_some_and(|r| r.contains(x, y)))
}

/// The entry under the point (x, y) of the list's window.
pub fn entry_at(l: &JumpLayout, x: i32, y: i32) -> Option<usize> {
    l.rows.iter().position(|r| r.contains(x, y))
}

/// Paints the list's window into `fb` (at least `l.width` x `l.height`): the Basic frame, the face,
/// the categories' titles, the entry under the pointer (`hot`) lit (a place with its pin, lit too
/// when the pointer is on it: `pin_hot`), each entry's picture and words.
pub fn paint(fb: &mut Framebuffer, l: &JumpLayout, entries: &[(Option<Icon>, String)], hot: Option<usize>, pin_hot: bool) {
    let e = l.edge;
    let face = Rect::new(e, e, l.width - 2 * e, l.height - 2 * e);
    for y in 0..face.h {
        let i = (menu::row_of(y, face.h, FACE_ROWS, FACE_MARGIN, FACE_MARGIN) * 4) as usize;
        let p = u32::from_be_bytes([255, FACE[i], FACE[i + 1], FACE[i + 2]]);
        fb.fill(Rect::new(face.x, face.y + y, face.w, 1), p);
    }
    fb.frame(Rect::new(0, 0, l.width, l.height), overflow::FRAME, overflow::FRAME);
    if let Some(top) = l.tasks_top {
        overflow::paint_band(fb, Rect::new(face.x, top, face.w, face.bottom() - top));
    }
    match hot.and_then(|i| l.rows.get(i).map(|&r| (i, r))) {
        // A place: its name's box and its pin's, sharing a column; the pointer on the pin dims the name's.
        Some((i, r)) if let Some(pin) = l.pins.get(i).copied().flatten() => {
            menu::hot_box(fb, Rect::new(r.x, r.y, pin.x - r.x + 1, r.h), if pin_hot { 0 } else { 2 }, 0);
            menu::hot_box(fb, pin, 2, 1);
        }
        Some((_, r)) => menu::hot_row(fb, r),
        None => {}
    }
    let font = l.dpi.letters(false);
    for (title, x, y) in &l.titles {
        smoothed(fb, font, *x, *y, title, TITLE_INK);
        // The line from 6 columns after the title to 5 before the face's right, at alpha 77.
        let (from, line_y) = (x + font.measure(title) + 6, y - l.dpi.measured(TITLE_CELL) + 11 * l.dpi.quarters() / 4);
        for px in from..face.right() - 5 {
            fb.over_premultiplied(px, line_y, LINE);
        }
    }
    // PROVISIONAL until measured: a separator's line, as a title's, across the row.
    for r in l.rows[..l.places].iter().filter(|r| r.h == 0) {
        for px in r.x + 2..r.right() - 2 {
            fb.over_premultiplied(px, r.y, LINE);
        }
    }
    if let Some((i, pin)) = hot.and_then(|i| Some((i, l.pins.get(i).copied().flatten()?))) {
        let n = l.dpi.tray_icon();
        let glyph = crate::style_pictures::seven_jump(if l.pinned[i] { 0 } else { 1 }, n);
        fb.draw_icon(&glyph, pin.x + (pin.w - n + 1) / 2, pin.y + (pin.h - n) / 2);
    }
    for (k, ((icon, words), (row, at))) in entries.iter().zip(l.rows.iter().zip(&l.icons)).enumerate() {
        if let Some(icon) = icon {
            let pic = if icon.width == at.w { icon.clone() } else { icon.downscaled(at.w) };
            fb.draw_icon(&pic, at.x + (at.w - pic.width) / 2, at.y + (at.h - pic.height) / 2);
        }
        let (mut words, mut cut) = kept(words);
        // A place's name ends before its pin's box (the "..." ending 2 columns before it).
        if k < l.places {
            let room = l.pins[k].map_or(row.right() - 4, |pin| pin.x - 2) - l.text_x;
            while font.measure(&format!("{words}{}", if cut { "..." } else { "" })) > room && !words.is_empty() {
                words = &words[..words.char_indices().last().map_or(0, |(i, _)| i)];
                cut = true;
            }
        }
        smoothed(fb, font, l.text_x, row.y + 2, &if cut { format!("{words}...") } else { words.to_string() }, TEXT);
    }
}

/// The categories' titles' ink, and their line's: 003399 at alpha 77, premultiplied.
const TITLE_INK: u32 = 0xFF00_3399;
const LINE: u32 = 0x4D00_0F2E;

/// Paints the Aero list into `fb`, the window's picture with DWM's shadow round it (`flyout::SHADOW`
/// wider and higher than the layout): DWM's frame over `glass`, the glass behind the window without
/// its reflection, for a window at `at` on its screen of `screen` pixels; the face and its entries
/// as `paint`.
#[allow(clippy::too_many_arguments)]
pub fn paint_aero(
    fb: &mut Framebuffer,
    l: &JumpLayout,
    entries: &[(Option<Icon>, String)],
    hot: Option<usize>,
    pin_hot: bool,
    glass: &Framebuffer,
    at: (i32, i32),
    screen: (i32, i32),
) {
    let [left, top, ..] = flyout::SHADOW;
    flyout::paint(fb, l.dpi, left, top, l.width, l.height, glass, at, screen);
    let mut window = Framebuffer::new(l.width, l.height, 0);
    paint(&mut window, l, entries, hot, pin_hot);
    let e = l.edge;
    fb.blit_part(&window, Rect::new(e, e, l.width - 2 * e, l.height - 2 * e), left + e, top + e);
}

/// Windows 7's smoothed letters' share of black (of 255) in a pixel, by the sum of its three
/// ClearType levels (0..=18): Windows draws the same letters as with ClearType, each pixel grey by
/// how much ink its three parts hold (fitted on two lists' 12 000 pixels of letters: within 1 on
/// average, up to 18 off on a few; 7, never seen, between its neighbours).
const GREY: [u8; 19] = [0, 8, 18, 28, 46, 62, 74, 83, 92, 113, 122, 139, 159, 173, 190, 214, 228, 241, 255];
/// Bevel95's ClearType letters drawn black on white: a channel at each level, 0..=6.
const ON_WHITE: [u32; 7] = [255, 234, 212, 186, 155, 114, 0];

/// Letters `s` in `ink` with their cell's top-left at (x, y), smoothed as Windows 7 draws a layered
/// window's (`GREY`).
fn smoothed(fb: &mut Framebuffer, font: &Font, x: i32, y: i32, s: &str, ink: u32) {
    let (w, h, x0) = (font.measure(s) + 4, font.height, x - 2);
    let mut white = Framebuffer::new(w, h, 0xFFFF_FFFF);
    font.draw(&mut white, 2, 0, s, TEXT);
    let level = |v: u32| ON_WHITE.iter().enumerate().min_by_key(|&(_, &o)| o.abs_diff(v)).map_or(0, |(k, _)| k);
    for j in 0..h {
        for i in 0..w {
            let (px, py) = (x0 + i, y + j);
            let p = white.get(i, j);
            let sum: usize = [16, 8, 0].iter().map(|&c| level((p >> c) & 255)).sum();
            if sum == 0 || px < 0 || py < 0 || px >= fb.width || py >= fb.height {
                continue;
            }
            let (bg, a) = (fb.get(px, py), u32::from(GREY[sum]));
            let out = |c: u32| (((bg >> c) & 255) * (255 - a) + ((ink >> c) & 255) * a + 127) / 255;
            fb.set(px, py, 0xFF00_0000 | out(16) << 16 | out(8) << 8 | out(0));
        }
    }
}

/// How much of the list shows (0 to 1) `ms` after it began to open (`opening`) or to close.
pub fn shown(opening: bool, ms: f32) -> f32 {
    let t = (ms / MOTION_MS).clamp(0.0, 1.0);
    if opening { 1.0 - (1.0 - t) * (1.0 - t) } else { 1.0 - t * t }
}

/// How many rows below its place the list stands while `shown` of it shows.
pub fn sunk(dpi: Dpi, shown: f32) -> i32 {
    ((5 * dpi.quarters()) as f32 * (1.0 - shown)).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    const IE: [&str; 3] = ["Internet Explorer", UNPIN, CLOSE_ONE];

    /// Windows 7's lists at 96 DPI under Aero: Internet Explorer open (the face 247 x 76, its frame
    /// at the screen's left edge: the entries' lights from column 15, rows 954, 976, 998 of a window
    /// at row 940, the pictures from 17, 956) and Windows PowerShell (the face 217 wide).
    #[test]
    fn the_list_is_laid_out_as_windows_7s() {
        let e = flyout::border(Dpi::P100);
        let l = layout(Dpi::P100, &IE, e);
        assert_eq!((l.width - 2 * e, l.height - 2 * e), (247, 76));
        assert_eq!(l.rows, [Rect::new(15, 14, 234, 20), Rect::new(15, 36, 234, 20), Rect::new(15, 58, 234, 20)]);
        assert_eq!(l.icons[0], Rect::new(17, 16, 16, 16));
        assert_eq!(l.text_x, 39);
        assert_eq!(layout(Dpi::P100, &IE[..2], e).height - 2 * e, 54);
        let shell = layout(Dpi::P100, &["Windows PowerShell", PIN, CLOSE_ONE], e);
        assert_eq!(shell.width - 2 * e, 217);
        assert_eq!(entry_at(&l, 20, 40), Some(1));
        assert_eq!(entry_at(&l, 20, 34), None, "between two entries");
        assert_eq!(entry_at(&l, 10, 40), None, "left of the light");
    }

    /// Windows 7's faces at 120..192 DPI (2026-12-09): Notepad (open, not pinned: the narrowest
    /// face), Windows Media Player (pinned), the calculator pinned as "Measuring a Jump List with a
    /// rather long program name"; each entry's light, picture and letters.
    #[test]
    fn the_list_follows_windows_7_at_every_scale() {
        const NOTEPAD: [&str; 3] = ["Notepad", PIN, CLOSE_ONE];
        const PLAYER: [&str; 2] = ["Windows Media Player", UNPIN];
        const LONG: [&str; 2] = ["Measuring a Jump List with a rather long program name", UNPIN];
        let face = |q: i32, lines: &[&str]| {
            let l = layout(Dpi { quarters: q }, lines, 0);
            (l.width, l.height)
        };
        assert_eq!([face(5, &NOTEPAD), face(6, &NOTEPAD), face(7, &NOTEPAD), face(8, &NOTEPAD)], [(269, 88), (323, 103), (378, 118), (434, 124)]);
        assert_eq!([face(5, &PLAYER), face(6, &PLAYER), face(7, &PLAYER), face(8, &PLAYER)], [(302, 62), (360, 72), (412, 82), (470, 86)]);
        assert_eq!([face(5, &LONG), face(6, &LONG), face(7, &LONG), face(8, &LONG)], [(456, 62), (542, 72), (631, 82), (722, 86)]);
        let rows = |q: i32| layout(Dpi { quarters: q }, &NOTEPAD, 0).rows.iter().map(|r| (r.y, r.h)).collect::<Vec<_>>();
        assert_eq!(rows(5), [(5, 24), (32, 24), (58, 24)]);
        assert_eq!(rows(6), [(5, 29), (37, 29), (68, 29)]);
        assert_eq!(rows(7), [(5, 34), (42, 34), (78, 34)]);
        assert_eq!(rows(8), [(5, 36), (44, 36), (82, 36)]);
        let l = layout(Dpi { quarters: 6 }, &NOTEPAD, 0);
        assert_eq!((l.rows[1].x, l.rows[1].w, l.icons[1], l.text_x), (7, 310, Rect::new(7, 40, 24, 24), 39));
        let l = layout(Dpi { quarters: 8 }, &NOTEPAD, 0);
        assert_eq!((l.icons[0], l.icons[2], l.text_x), (Rect::new(9, 7, 32, 32), Rect::new(5, 86, 32, 32), 47));
        assert_eq!(layout(Dpi { quarters: 7 }, &NOTEPAD, 0).icons[0], Rect::new(9, 8, 28, 28), "the program's centred");
    }

    /// A name past 63 characters: Windows 7 keeps 63 and draws "..." after them, the face as wide as
    /// the 63 (2026-12-09: 645 and 859 wide at 144 and 192 DPI; one word of 102 letters, 753 at 192).
    #[test]
    fn a_long_name_keeps_63_characters() {
        let named = |q: i32, name: &str| layout(Dpi { quarters: q }, &[name, UNPIN], 0).width;
        let words = "A much longer program name to measure how wide the Jump List of Windows 7 grows";
        assert_eq!((named(6, words), named(8, words)), (645, 859));
        assert_eq!(named(8, &"Supercalifragilisticexpialidocious".repeat(3)), 753);
        assert_eq!(kept(words), ("A much longer program name to measure how wide the Jump List of", true));
        assert_eq!(kept("Notepad"), ("Notepad", false));
    }

    /// The face (picture 779 stretched), an entry under the pointer and the letters, as Windows 7
    /// painted them (pixels of the captures of 2026-12-09, over the face of 76 rows).
    #[test]
    fn the_list_paints_its_face_light_and_words() {
        let l = layout(Dpi::P100, &IE, 1);
        let mut fb = Framebuffer::new(l.width, l.height, 0);
        paint(&mut fb, &l, &[(None, IE[0].into()), (None, IE[1].into()), (None, IE[2].into())], Some(1), false);
        let face = |y: i32| fb.get(l.width - 4, 1 + y) & 0xFF_FFFF;
        assert_eq!([face(0), face(8), face(32), face(36), face(75)], [0xF1F6FB, 0xF1F6FB, 0xFFFFFF, 0xFFFFFF, 0xF1F6FB]);
        let r = l.rows[1];
        let at = |x: i32, y: i32| fb.get(r.x + x, r.y + y) & 0xFF_FFFF;
        assert_eq!([at(3, 0), at(3, 1), at(3, 2), at(3, 19)], [0x7DA2CE, 0xEBF4FD, 0xDDECFD, 0x7DA2CE]);
        // The words in grey (an entry not lit): black ink, no colour fringe.
        let r = l.rows[2];
        let ink: Vec<u32> = (l.text_x..l.width).flat_map(|x| (r.y..r.bottom()).map(move |y| (x, y))).map(|(x, y)| fb.get(x, y)).collect();
        assert!(ink.iter().any(|&p| p & 0xFF_FFFF < 0x30_3030), "black letters");
        assert!(ink.iter().all(|&p| { let (r, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255); r.abs_diff(b) < 12 && g.abs_diff(b) < 8 }));
    }

    /// Explorer's places come first, under a title per category (pinned, then frequent), each with
    /// its pin on its right; then the tasks' part, the program's own entry first.
    #[test]
    fn places_come_under_their_titles_above_the_tasks() {
        let places = [("Pinned", "Downloads", Some(true)), ("Frequent", "Windows", Some(false)), ("Frequent", "System32", Some(false))];
        let l = layout_with(Dpi::P100, &places, &["Windows Explorer", UNPIN], 1);
        assert_eq!((l.places, l.rows.len(), l.pins.len()), (3, 5, 3));
        assert_eq!(l.pinned, [true, false, false]);
        assert_eq!(l.titles.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), ["Pinned", "Frequent"]);
        assert!(l.titles[1].2 > l.rows[0].bottom() && l.titles[1].2 < l.rows[1].y, "the second title between its places and the first");
        assert!(l.rows.windows(2).all(|w| w[0].bottom() <= w[1].y), "rows in order, none over another");
        let top = l.tasks_top.unwrap();
        assert!(l.rows[2].bottom() <= top && top < l.rows[3].y, "the tasks' part below the places");
        assert_eq!(l.icons[3].h, l.icons[3].w, "the program's picture is the first task's");
        let pin = l.pins[1].unwrap();
        assert_eq!((pin_at(&l, pin.x + 1, pin.y + 1), entry_at(&l, pin.x + 1, pin.y + 1)), (Some(1), Some(1)));
        assert_eq!(pin_at(&l, l.text_x, l.rows[1].y + 1), None);
        assert_eq!(layout(Dpi::P100, &IE, 1).tasks_top, None);
        // A program's own tasks: no pins; a separator's row has no height, between its neighbours.
        let own = [("Tasks", "Store", None), ("Tasks", "", None), ("Tasks", "Library", None)];
        let l = layout_with(Dpi::P100, &own, &["Steam"], 1);
        assert_eq!((&l.pins[..], l.rows[1].h), (&[None; 3][..], 0));
        assert!(l.rows[0].bottom() < l.rows[1].y && l.rows[1].y < l.rows[2].y);
        assert_eq!((entry_at(&l, l.text_x, l.rows[1].y), pin_at(&l, l.rows[0].right() - 2, l.rows[0].y + 1)), (None, None));
    }

    /// Opening and closing as Windows 7's films: each frame `a` shown and 20 (1 - a) rows low.
    /// The rows of Windows Explorer's list with places, measured on Windows 7 at 96 and 144 DPI.
    #[test]
    fn places_sit_where_windows_7_puts_them() {
        let places = [("Pinned", "Desktop", Some(true)), ("Frequent", "Pictures", Some(false)), ("Frequent", "Music", Some(false)), ("Frequent", "Videos", Some(false))];
        let tasks = ["Windows Explorer", "Unpin this program from taskbar"];
        let l = layout_with(Dpi::P100, &places, &tasks, 0);
        assert_eq!(l.rows.iter().map(|r| r.y).collect::<Vec<_>>(), [27, 73, 95, 117, 163, 185]);
        assert_eq!((l.width, l.height, l.tasks_top), (247, 214, Some(152)));
        assert_eq!(l.pins[0].map(|p| (p.x, p.right())), Some((214, 241)));
        let five = [("Pinned", "Desktop", Some(true)), ("Pinned", "Documents", Some(true)), places[1], places[2], places[3]];
        let l = layout_with(Dpi::P150, &five, &tasks, 0);
        assert_eq!(l.rows.iter().map(|r| r.y).collect::<Vec<_>>(), [37, 68, 133, 164, 195, 260, 291]);
        assert_eq!((l.height, l.tasks_top, l.pins[0].map(|p| p.w)), (329, Some(239), Some(40)));
    }

    #[test]
    fn the_list_rises_and_sinks_as_it_fades() {
        assert_eq!((shown(true, 0.0), shown(true, MOTION_MS)), (0.0, 1.0));
        assert_eq!((shown(false, 0.0), shown(false, 1000.0)), (1.0, 0.0));
        assert!(shown(true, 30.0) > 0.3 && shown(false, 30.0) > 0.95, "quick to open, slow to start closing");
        let film = [(0.265, 15), (0.475, 11), (0.544, 9), (0.666, 7), (0.714, 6), (0.879, 2), (0.96, 1), (0.972, 1), (1.0, 0), (0.032, 19), (0.361, 13), (0.729, 5)];
        for (a, dy) in film {
            assert_eq!(sunk(Dpi::P100, a), dy, "{a}");
        }
        assert_eq!(sunk(Dpi::P150, 0.0), 30);
    }
}
