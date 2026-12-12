//! Aero Peek's look under Windows 7's Aero, measured on Windows 7 Ultimate SP1 in a virtual machine
//! at 96 DPI (a 2560x1323 screen, 2026-12-09), each scene over a black, a white and the wallpaper:
//!
//! - **The fade.** A peek coming, going and moving to another window is one fade of the whole
//!   screen: each pixel goes evenly from the screen as it was to the screen as it is now, in about
//!   200 ms (`FADE_MS`; films at 100%: 191 to 213 ms, both ways and from window to window). Within
//!   4 units of that mix at every frame, where windows overlap too (each window fading by itself
//!   would show the one under it through the one above).
//! - **The sheets.** Each window the peek hides leaves a sheet of glass where its frame was (DWM's
//!   extended frame bounds), unless it is a tool window or has neither a caption nor a sizing
//!   border. The glass is neither blurred nor coloured. Over the screen, first DWM's reflection
//!   (the bar's picture stretched over the screen, the nearest texel, its whole alpha) wherever a
//!   sheet lies, once however many lie there; then each sheet, the back one first: the top
//!   corners' glow in white (DWMWindow part 34's picture, unscaled from each top corner, the right
//!   one mirrored; 0.75 of it on the active window's sheet, 0.375 on the others') inside the outer
//!   line, and over all that the outline and the shadow (`SHEET`, a nine-grid: a dark line outside
//!   a light one, at 0.6 on an inactive window and 0.8 on the active one; rounded corners; each
//!   kind's own shadow). The reflection and the glow lie only inside the rounded corners.
//!   Checked over black and white on two scenes (seven sheets, two of them overlapping): within one
//!   unit for 99% of the pixels, at most 18 off at a few corner pixels.
//! - The window peeked at stays in front of the sheets; the desktop and its icons, the bar and the
//!   previews stay as they are.
//!
//! On the VM some sheets lost their reflection (the glow alone left) after other windows had been
//! activated, a different few each time: taken as the VM's 3D driver, since Windows drew it on a
//! fresh scene's every sheet; here every sheet has it.
//! shortcut: the sheets measured at 96 DPI are drawn at every DPI; upgrade from captures at the
//! other four.

use crate::art::{Look, Pic};
use crate::fb::{Framebuffer, Rect};

/// How long a peek's fade takes.
pub const FADE_MS: u32 = 200;

/// The share (of 255) still shown of the screen as it was, `ms` into a fade.
pub fn fading(ms: u32) -> u8 {
    ((255 * FADE_MS.saturating_sub(ms) + FADE_MS / 2) / FADE_MS) as u8
}

/// A window the peek hides: where its frame shows on the screen, and whether it is the active one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sheet {
    pub rect: Rect,
    pub active: bool,
    /// A maximized window: its rect is its window's, partly off the screen (from -8, -8 at 96 DPI),
    /// and its sheet has no glow (Windows 7, 2026-12-10: the reflection alone at its top).
    pub maximized: bool,
}

/// The nine-grid's margins (left, top, right, bottom: the shadow's reach), its corner squares, its
/// size.
const MARGIN: [i32; 4] = [13, 12, 17, 19];
const CORNER: i32 = 24;
const GRID_W: i32 = 79;
const GRID_H: i32 = 80;

/// An inactive window's sheet, then the active one's: per pixel the outline's and shadow's grey
/// (premultiplied) and alpha, and 1 where the reflection and the glow lie under them.
const SHEET: Pic = crate::art::pic_exactly::<{ 79 * 80 * 3 * 2 }>("seven/peek-sheet", Look::Win7);

/// The top corners' glow (DWMWindow part 34's first picture: 228 x 175 alphas).
const GLOW: Pic = crate::art::pic_exactly::<{ 228 * 175 }>("seven/dwm-glow-34", Look::Win7);
const GLOW_W: i32 = 228;
const GLOW_H: i32 = 175;

/// Where a sheet's column or row `v` (from its corner; the shadow's are negative or past `n`) is in
/// the nine-grid, whose margin on that side is `margin`.
fn grid(v: i32, margin: i32, n: i32) -> i32 {
    if v < CORNER {
        margin + v
    } else if v >= n - CORNER {
        margin + 2 * CORNER + 1 - n + v
    } else {
        margin + CORNER
    }
}

/// The sheets of `sheets` (back to front, screen pixels) over the region `at` of the screen, the
/// reflection stretched over the monitor `screen`: the picture over black (premultiplied greys) and
/// each pixel's alpha, as a layered window takes them (`fb::premultiplied`).
pub fn paint(at: Rect, screen: Rect, sheets: &[Sheet]) -> (Framebuffer, Vec<u8>) {
    let (w, h) = (at.w.max(0), at.h.max(0));
    let n = (w * h) as usize;
    let grids = SHEET.bytes();
    let glow = GLOW.bytes();
    let cell = |s: &Sheet, u: i32, v: i32| {
        let [left, top, _, _] = MARGIN;
        let k = 3 * (if s.active { GRID_W * GRID_H } else { 0 } + grid(v, top, s.rect.h) * GRID_W + grid(u, left, s.rect.w)) as usize;
        (grids[k], grids[k + 1], grids[k + 2] != 0)
    };
    // Each sheet's pixels on the region: (column on the region, row, column on the sheet, row).
    let rows = |top: i32, v0: i32, v1: i32| (v0..v1).map(move |v| (v, top + v - at.y)).filter(move |&(_, y)| (0..h).contains(&y));
    let column = |s: &Sheet, u: i32| s.rect.x + u - at.x;
    let (mut p, mut a) = (vec![0f32; n], vec![0f32; n]);
    // Under every sheet once, inside its rounded corners: the reflection.
    let mut under = vec![false; n];
    for s in sheets {
        for (v, y) in rows(s.rect.y, 0, s.rect.h) {
            let corner_row = v < CORNER || v >= s.rect.h - CORNER;
            for u in 0..s.rect.w {
                let x = column(s, u);
                if (0..w).contains(&x) && (!corner_row || (u >= CORNER && u < s.rect.w - CORNER) || cell(s, u, v).2) {
                    under[(y * w + x) as usize] = true;
                }
            }
        }
    }
    for (i, _) in under.iter().enumerate().filter(|&(_, &u)| u) {
        let (x, y) = (at.x + i as i32 % w.max(1) - screen.x, at.y + i as i32 / w.max(1) - screen.y);
        let (grey, alpha) = super::glass::reflection_texel(x, y, screen.w, screen.h);
        a[i] = f32::from(alpha) / 255.0;
        p[i] = f32::from(grey) * a[i];
    }
    let over = |p: &mut f32, a: &mut f32, grey: f32, alpha: f32| {
        *p = grey + (1.0 - alpha) * *p;
        *a = alpha + (1.0 - alpha) * *a;
    };
    for s in sheets {
        let (sw, sh) = (s.rect.w, s.rect.h);
        // The glow's white, inside the outer line and the rounded corners.
        let share = if s.maximized { 0.0 } else if s.active { 0.75 } else { 0.375 } / 255.0;
        for (v, y) in rows(s.rect.y, 1, (sh - 1).min(GLOW_H)) {
            for u in 1..sw - 1 {
                let side = if 2 * u < sw { u } else { sw - 1 - u };
                let x = column(s, u);
                let corner = (v < CORNER || v >= sh - CORNER) && side < CORNER;
                if side >= GLOW_W || !(0..w).contains(&x) || (corner && !cell(s, u, v).2) {
                    continue;
                }
                let g = share * f32::from(glow[(v * GLOW_W + side) as usize]);
                let i = (y * w + x) as usize;
                over(&mut p[i], &mut a[i], 255.0 * g, g);
            }
        }
        // The outline and the shadow: the whole of the rows by the corners, the sides between.
        let [left, top, right, bottom] = MARGIN;
        for (v, y) in rows(s.rect.y, -top, sh + bottom) {
            let between = v >= CORNER && v < sh - CORNER && sw > 2 * CORNER;
            let spans = if between { [(-left, CORNER), (sw - CORNER, sw + right)] } else { [(-left, sw + right), (0, 0)] };
            for (u0, u1) in spans {
                for u in u0..u1 {
                    let x = column(s, u);
                    let (grey, alpha, _) = cell(s, u, v);
                    if alpha != 0 && (0..w).contains(&x) {
                        let i = (y * w + x) as usize;
                        over(&mut p[i], &mut a[i], f32::from(grey), f32::from(alpha) / 255.0);
                    }
                }
            }
        }
    }
    let over_black =
        Framebuffer { width: w, height: h, pixels: p.iter().map(|&g| 0xFF00_0000 | (0x01_0101 * ((g + 0.5) as u32).min(255))).collect() };
    let coverage = a.iter().map(|&a| ((a * 255.0 + 0.5) as u32).min(255) as u8).collect();
    (over_black, coverage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fade_is_even_over_its_time() {
        assert_eq!(fading(0), 255);
        assert_eq!(fading(100), 128);
        assert_eq!(fading(FADE_MS), 0);
        assert_eq!(fading(10_000), 0);
    }

    #[test]
    fn a_sheet_inside_its_corners_is_the_reflection_alone() {
        let [left, top, _, _] = MARGIN;
        for active in [0, GRID_W * GRID_H] {
            let k = 3 * (active + (top + CORNER) * GRID_W + left + CORNER) as usize;
            assert_eq!(&SHEET.bytes()[k..k + 3], &[0, 0, 1]);
        }
    }

    /// The VM's first scene (three windows: one inactive alone; one active over another, its
    /// reflection laid once where they overlap), the pixels of its captures over black and over
    /// white at outlines, corners, glows, shadows and insides.
    #[test]
    fn the_sheets_match_windows_7s() {
        let screen = Rect::new(0, 0, 2560, 1323);
        let sheets = [
            Sheet { rect: Rect::new(400, 100, 600, 400), active: false, maximized: false },
            Sheet { rect: Rect::new(1395, 555, 390, 310), active: false, maximized: false },
            Sheet { rect: Rect::new(760, 330, 520, 360), active: true, maximized: false },
        ];
        let (over_black, coverage) = paint(screen, screen, &sheets);
        let seen: [(i32, i32, u32, u32); 23] = [
            (1395, 700, 0, 97),
            (1396, 700, 154, 249),
            (1397, 700, 5, 244),
            (1395, 555, 0, 235),
            (1397, 557, 5, 85),
            (1400, 560, 48, 250),
            (1420, 600, 43, 249),
            (1700, 580, 52, 255),
            (1600, 866, 0, 197),
            (1600, 870, 0, 240),
            (1785, 700, 0, 180),
            (1790, 700, 0, 240),
            (900, 400, 0, 237),
            (990, 420, 20, 255),
            (999, 450, 8, 102),
            (1000, 450, 14, 180),
            (800, 693, 0, 139),
            (800, 700, 0, 216),
            (770, 340, 96, 249),
            (1270, 340, 96, 251),
            (1281, 695, 0, 198),
            (600, 98, 0, 219),
            (402, 102, 12, 87),
        ];
        for (x, y, black, white) in seen {
            let i = (y * screen.w + x) as usize;
            let grey = over_black.get(x, y) & 255;
            let on_white = grey + 255 - u32::from(coverage[i]);
            assert!(grey.abs_diff(black) <= 1 && on_white.abs_diff(white) <= 1, "({x}, {y}): {grey}/{on_white}, Windows {black}/{white}");
        }
    }

    /// Two maximized windows on the VM (2560x1315): their sheets from -8, -8, no glow at either top
    /// corner.
    #[test]
    fn maximized_sheets_have_no_glow() {
        let screen = Rect::new(0, 0, 2560, 1315);
        let rect = Rect::new(-8, -8, 2576, 1291);
        let sheets = [Sheet { rect, active: false, maximized: true }, Sheet { rect, active: true, maximized: true }];
        let (over_black, coverage) = paint(screen, screen, &sheets);
        for (x, y, black, white) in [(2480, 5, 0, 255), (2520, 60, 0, 255), (1280, 20, 22, 255), (100, 20, 15, 252)] {
            let grey = over_black.get(x, y) & 255;
            let on_white = grey + 255 - u32::from(coverage[(y * screen.w + x) as usize]);
            assert!(grey.abs_diff(black) <= 2 && on_white.abs_diff(white) <= 2, "({x}, {y}): {grey}/{on_white}, Windows {black}/{white}");
        }
    }
}
