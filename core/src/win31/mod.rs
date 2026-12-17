//! Windows 3.1's look (2026-12-10; decisions.md, "Windows 3.1 look"): its colors (the Windows Default
//! scheme as 3.1's USER had it built in), its two fonts (the System font for captions, menus, dialogs
//! and buttons; MS Sans Serif 8 for icon labels), and the painters of its windows and controls,
//! measured on the 3.1 Reference PC's captures (docs/theme-spec.md, "Windows 3.1"). Everything is
//! drawn in Windows' 16 logical colors; the pictures are VGA.DRV's and the programs' own
//! (`art/src/win31.rs`).
//!
//! What uses it: the desktop's minimized windows and the Task List (`desktop`, `task_list`), the
//! message boxes (`msgbox`), Program Manager (`progman`) and Quick Search in 3.1's dress. Bevel95's
//! other windows borrow the 95 look under the 3.1 style (`theme::BarStyle::windows_look`).

pub mod controls;
pub mod desktop;
pub mod frame;
pub mod menu;
pub mod msgbox;
pub mod pictures;
pub mod reduce;
pub mod run;
pub mod session;
pub mod task_list;

use std::sync::LazyLock;

use crate::art::Rows;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Font;
use crate::theme::rgb;

/// Windows 3.1's system colors in the Windows Default scheme (built into its USER: WIN.INI on the
/// Reference PC has no [colors] section, CONTROL.INI's schemes list it by name only), as the
/// captures show them through the emulated screen's palette, translated back to the logical 16.
#[derive(Clone, Copy, Debug)]
pub struct Scheme {
    /// The desktop (Background).
    pub desktop: u32,
    /// Program Manager's and other MDI frames' inside (AppWorkspace).
    pub app_workspace: u32,
    pub window: u32,
    pub window_text: u32,
    pub menu: u32,
    pub menu_text: u32,
    pub active_title: u32,
    pub inactive_title: u32,
    pub title_text: u32,
    pub inactive_title_text: u32,
    /// The sizing border of the window in front and of the others.
    pub active_border: u32,
    pub inactive_border: u32,
    pub window_frame: u32,
    pub scrollbar: u32,
    pub button_face: u32,
    pub button_shadow: u32,
    pub button_text: u32,
    pub button_highlight: u32,
    pub gray_text: u32,
    pub highlight: u32,
    pub highlight_text: u32,
}

pub const BLACK: u32 = rgb(0x000000);
pub const WHITE: u32 = rgb(0xFFFFFF);
pub const SILVER: u32 = rgb(0xC0C0C0);
pub const GRAY: u32 = rgb(0x808080);
pub const NAVY: u32 = rgb(0x000080);

/// Windows Default.
pub const DEFAULT: Scheme = Scheme {
    desktop: SILVER,
    app_workspace: WHITE,
    window: WHITE,
    window_text: BLACK,
    menu: WHITE,
    menu_text: BLACK,
    active_title: NAVY,
    inactive_title: WHITE,
    title_text: WHITE,
    inactive_title_text: BLACK,
    active_border: SILVER,
    inactive_border: SILVER,
    window_frame: BLACK,
    scrollbar: SILVER,
    button_face: SILVER,
    button_shadow: GRAY,
    button_text: BLACK,
    button_highlight: WHITE,
    gray_text: GRAY,
    highlight: NAVY,
    highlight_text: WHITE,
};

/// The System font: VGASYS.FON's one font, 16 pixels (the stored letters).
pub fn system() -> &'static Font {
    static FONT: LazyLock<Font> = LazyLock::new(|| crate::text::stored("System", 16, false).expect("the stored System letters"));
    &FONT
}

/// MS Sans Serif 8 (icon labels, status bars).
pub fn small() -> &'static Font {
    crate::text::ms_sans_serif()
}

/// The fonts a 3.1 painter draws with.
#[derive(Clone, Copy)]
pub struct Fonts31<'a> {
    pub system: &'a Font,
    pub small: &'a Font,
}

impl Fonts31<'static> {
    /// The stored letters.
    pub fn stored() -> Fonts31<'static> {
        Fonts31 { system: system(), small: small() }
    }
}

/// One of 3.1's pictures (`art/src/win31.rs`), looked up while the core is built: `art!("win31/close")`
/// is a `const { }` block, so it cannot be called while a program runs. (Until 2026-12-12 a `const fn`
/// called at run time by the drawing code: the lookup then walked bevel-art's whole table, so every
/// program carried every picture, about 19 MB each. `art/tests/one_place.rs` refuses such a wrapper.)
/// A name chosen while the program runs picks between `art!` arms of a `match`.
macro_rules! art {
    ($what:expr) => {
        const { $crate::art::rows_at($what, $crate::art::Look::Win31, $crate::art::Depth::Sixteen) }
    };
}
pub(crate) use art;

/// The programs' 32 x 32 pictures (`program/...`), looked up while the core is built.
const PROGRAM_PICTURES: [(&str, &Rows); 28] = [
    ("program/group", art!("win31/program/group")),
    ("program/window", art!("win31/program/window")),
    ("program/msdos", art!("win31/program/msdos")),
    ("program/dos", art!("win31/program/dos")),
    ("program/progman", art!("win31/program/progman")),
    ("program/winfile", art!("win31/program/winfile")),
    ("program/control", art!("win31/program/control")),
    ("program/notepad", art!("win31/program/notepad")),
    ("program/calc", art!("win31/program/calc")),
    ("program/pbrush", art!("win31/program/pbrush")),
    ("program/write", art!("win31/program/write")),
    ("program/cardfile", art!("win31/program/cardfile")),
    ("program/calendar", art!("win31/program/calendar")),
    ("program/clock", art!("win31/program/clock")),
    ("program/terminal", art!("win31/program/terminal")),
    ("program/recorder", art!("win31/program/recorder")),
    ("program/charmap", art!("win31/program/charmap")),
    ("program/mplayer", art!("win31/program/mplayer")),
    ("program/soundrec", art!("win31/program/soundrec")),
    ("program/packager", art!("win31/program/packager")),
    ("program/clipbrd", art!("win31/program/clipbrd")),
    ("program/printman", art!("win31/program/printman")),
    ("program/pifedit", art!("win31/program/pifedit")),
    ("program/setup", art!("win31/program/setup")),
    ("program/winmine", art!("win31/program/winmine")),
    ("program/sol", art!("win31/program/sol")),
    ("program/winhelp", art!("win31/program/winhelp")),
    ("program/regedit", art!("win31/program/regedit")),
];

/// A program's picture by its name (`program/notepad`), as an `Icon`.
pub fn program_picture(name: &str) -> Option<Icon> {
    PROGRAM_PICTURES.iter().find(|(n, _)| *n == name).map(|(_, r)| icon_of(r))
}

/// The color of a picture's letter (`.` and unknown letters: see-through).
fn letter_color(rows: &Rows, ch: u8) -> Option<u32> {
    rows.palette.iter().find(|(k, _)| *k == ch).map(|&(_, c)| rgb(c))
}

/// Draws a picture with its top left at (x, y): `.` leaves what is there, `~` inverts it.
pub fn draw_rows(fb: &mut Framebuffer, rows: &Rows, x: i32, y: i32) {
    draw_rows_part(fb, rows, Rect::new(0, 0, rows.w, rows.h), x, y);
}

/// Draws the part `part` of a picture with its top left at (x, y).
pub fn draw_rows_part(fb: &mut Framebuffer, rows: &Rows, part: Rect, x: i32, y: i32) {
    for dy in 0..part.h {
        let Some(row) = rows.rows.get((part.y + dy) as usize) else { continue };
        let row = row.as_bytes();
        for dx in 0..part.w {
            let Some(&ch) = row.get((part.x + dx) as usize) else { continue };
            let (px, py) = (x + dx, y + dy);
            if px < 0 || py < 0 || px >= fb.width || py >= fb.height {
                continue;
            }
            match ch {
                b'.' => {}
                b'~' => {
                    let under = fb.get(px, py);
                    fb.set(px, py, 0xFF00_0000 | (!under & 0xFF_FFFF));
                }
                c => {
                    if let Some(color) = letter_color(rows, c) {
                        fb.set(px, py, color);
                    }
                }
            }
        }
    }
}

/// A 3.1 picture as an `Icon` (premultiplied BGRA; see-through and inverted pixels left clear).
pub fn icon_of(rows: &Rows) -> Icon {
    let mut pixels = Vec::with_capacity((rows.w * rows.h) as usize);
    for y in 0..rows.h {
        let row = rows.rows[y as usize].as_bytes();
        for x in 0..rows.w {
            let c = row.get(x as usize).copied().unwrap_or(b'.');
            pixels.push(letter_color(rows, c).unwrap_or(0));
        }
    }
    Icon { width: rows.w, height: rows.h, pixels }
}

/// Draws `label` (`&` marks the access key) with the cell's top at `y`, the access key underlined as
/// 3.1 did: one row under the baseline, as wide as the letter's extent with the bold's overhang
/// (the System font's "F" 8; MS Sans Serif bold's "C" of Run's "Command Line:" 9: capture 11).
/// Returns the width drawn.
pub fn draw_label(fb: &mut Framebuffer, font: &Font, x: i32, y: i32, label: &str, color: u32, show_key: bool) -> i32 {
    let (text, key) = crate::text::split_access_key(label);
    let w = font.draw(fb, x, y, &text, color);
    if let (true, Some(k)) = (show_key, key) {
        let before: String = text.chars().take(k).collect();
        if let Some(ch) = text.chars().nth(k) {
            fb.hline(x + font.measure(&before), y + font.ascent + 1, font.glyph(ch).advance + font.overhang, color);
        }
    }
    w
}

/// The width of a label without its `&`.
pub fn label_width(font: &Font, label: &str) -> i32 {
    font.measure_label(label)
}

/// A gray (disabled) label as 3.1 drew it on a 16-color screen: plain gray (GrayString with the
/// GrayText color).
pub fn draw_gray_label(fb: &mut Framebuffer, font: &Font, x: i32, y: i32, label: &str, show_key: bool) -> i32 {
    draw_label(fb, font, x, y, label, GRAY, show_key)
}

/// Inverts `r` (clipped): 3.1's selected system-menu box, a pressed caption control.
pub fn invert(fb: &mut Framebuffer, r: Rect) {
    for y in r.y.max(0)..r.bottom().min(fb.height) {
        for x in r.x.max(0)..r.right().min(fb.width) {
            let p = fb.get(x, y);
            fb.set(x, y, 0xFF00_0000 | (!p & 0xFF_FFFF));
        }
    }
}

/// 3.1's dotted focus rectangle round `r` (DrawFocusRect on a 16-color screen, as the Exit Windows
/// box's focused OK shows it): every other pixel of each side, the corners left out, in `color`.
pub fn focus_rect(fb: &mut Framebuffer, r: Rect, color: u32) {
    let (x0, y0, x1, y1) = (r.x, r.y, r.right() - 1, r.bottom() - 1);
    let mut x = x0 + 2;
    while x < x1 {
        fb.set(x, y0, color);
        fb.set(x, y1, color);
        x += 2;
    }
    let mut y = y0 + 2;
    while y < y1 {
        fb.set(x0, y, color);
        y += 2;
    }
    let mut y = y0 + 1;
    while y < y1 {
        fb.set(x1, y, color);
        y += 2;
    }
}

/// A 1-pixel rectangle outline in one color.
pub fn outline(fb: &mut Framebuffer, r: Rect, color: u32) {
    fb.frame(r, color, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_font_is_stored() {
        let f = system();
        assert_eq!((f.height, f.ascent), (16, 13));
        // "File" in the menu bar: 24 wide (its title 40 = 8 + 24 + 8, the capture).
        assert_eq!(f.measure("File"), 24);
    }

    #[test]
    fn the_pictures_are_there() {
        let all = [art!("win31/close"), art!("win31/reduce"), art!("win31/zoom"), art!("win31/restore"), art!("win31/up"), art!("win31/check-boxes"), art!("win31/icon/question")];
        for (i, r) in all.iter().enumerate() {
            assert!(r.w > 0 && r.h > 0, "{i}");
        }
    }
}
