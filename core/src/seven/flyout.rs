//! Windows 7's Aero frame round its flyouts (the box of hidden icons): what the Desktop Window
//! Manager drew round an active window with a sizing border and no caption, the frame and its
//! shadow. Measured on Windows 7 Ultimate SP1 in a virtual machine (2026-12-09) at 96, 120, 144,
//! 168 and 192 DPI, each window over a black and a white screen and over glass sheets of known
//! pixels:
//!
//! - **The frame**: `border` pixels each side (8, 9, 11, 12, 13 at the five DPIs): from outside a
//!   dark line, a light one, the glass, a light line and a dark line, and round it the shadow
//!   (`SHADOW`, the same at every DPI). Each pixel is `bg * beta + glass * gamma + add`, `bg` the
//!   screen under it, `glass` the window's glass there (`glass::glass`); the three numbers come
//!   from DWM's own pixels for the DPI as a nine-grid (`FRAMES`: margins `SHADOW` round the
//!   window's corner squares of 24, its middle row and column stretched).
//! - **The reflection** lies over the glass and the light lines, not the dark ones
//!   (`glass::window_reflection`).
//! - **The white** over the same, `1 - (1 - glow) * (1 - band)`: the glow DWMWindow part 34's first
//!   picture at three quarters of its alpha, unscaled from each top corner (the left one on the
//!   window's left half, mirrored on its right half); the band part 43's first picture, 118 rows,
//!   stretched (linearly) from row `border - 1` down to row `(h + 2 * border - 5) / 4`, its last
//!   two rows under that. Each pixel of the bottom corners takes its own share of it (the flag
//!   byte of `FRAMES`).
//!
//! Checked on 26 windows of 100 to 500 rows and 8 boxes of hidden icons at the five DPIs: 0.14 to
//! 0.26 of a unit off on average, more than 5 off on at most 4 pixels of a window (a corner).
//! PROVISIONAL past about 250 rows: there the band's end is up to 10 units darker than Windows'
//! on its last two rows (a 500-row window at 168 DPI).

use super::Dpi;
use crate::art::{Look, Pic};
use crate::fb::{Framebuffer, Rect};

/// The shadow's reach past the window: left, top, right, bottom (the same at every DPI).
pub const SHADOW: [i32; 4] = [13, 12, 17, 19];

/// The window's corner squares in the nine-grid, and its width (13 + 24 + 1 + 24 + 17).
const CORNER: i32 = 24;
const GRID_W: i32 = 79;

/// DWM's frame at 96, 120, 144, 168 and 192 DPI (the nine-grid: per pixel the background's share,
/// the glass's, in 255ths, the colour added, and the flag byte: 128 under the reflection, plus its
/// share of the white in 127ths).
const FRAMES: [Pic; 5] = [
    crate::art::pic_exactly::<{ 79 * 80 * 4 }>("seven/dwm-frame-96", Look::Win7),
    crate::art::pic_exactly::<{ 79 * 80 * 4 }>("seven/dwm-frame-120", Look::Win7),
    crate::art::pic_exactly::<{ 79 * 80 * 4 }>("seven/dwm-frame-144", Look::Win7),
    crate::art::pic_exactly::<{ 79 * 80 * 4 }>("seven/dwm-frame-168", Look::Win7),
    crate::art::pic_exactly::<{ 79 * 80 * 4 }>("seven/dwm-frame-192", Look::Win7),
];

/// The top corners' glow (DWMWindow part 34's first picture: 228 x 175 alphas).
const GLOW: Pic = crate::art::pic_exactly::<{ 228 * 175 }>("seven/dwm-glow-34", Look::Win7);
const GLOW_W: i32 = 228;
const GLOW_H: i32 = 175;

/// The band of white down the frame (DWMWindow part 43's first picture, one alpha a row).
const BAND: [u8; 118] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 3, 3, 4, 5, 5, 6, 7, 7, 8, 9, 10,
    11, 12, 13, 14, 16, 17, 18, 19, 21, 23, 24, 26, 28, 29, 30, 33, 34, 37, 39, 41, 43, 46, 48, 50, 52, 54, 57, 60, 62,
    65, 68, 70, 73, 75, 78, 81, 83, 86, 88, 91, 94, 98, 101, 104, 107, 112, 116, 120, 124, 127, 131, 135, 138, 142, 145,
    149, 153, 155, 158, 162, 165, 167, 170, 173, 175, 178, 179, 183, 184, 186, 188, 189, 190, 192, 185, 159, 75, 3, 3,
];

/// The frame's thickness each side (measured at the five DPIs, carried on past 200%).
pub const fn border(dpi: Dpi) -> i32 {
    dpi.measured([8, 9, 11, 12, 13])
}

/// The band's white at row `r` of a window `h` rows high with a frame of `b`.
fn band(r: i32, h: i32, b: i32) -> f32 {
    let (start, end) = (b - 1, (h + 2 * b - 5) / 4);
    if r < start || r > end + 2 {
        return 0.0;
    }
    if r > end {
        return f32::from(BAND[(115 + r - end) as usize]) / 255.0;
    }
    let at = (r - start) as f32 * 115.0 / (end - start).max(1) as f32;
    let (i, f) = (at as usize, at.fract());
    (f32::from(BAND[i]) * (1.0 - f) + f32::from(BAND[(i + 1).min(115)]) * f) / 255.0
}

/// Where a window's column or row `v` (from its corner; the shadow's are negative or past `n`)
/// is in the nine-grid, whose margin on that side is `margin`.
fn grid(v: i32, margin: i32, n: i32) -> i32 {
    if v < CORNER {
        margin + v
    } else if v >= n - CORNER {
        margin + 2 * CORNER + 1 - n + v
    } else {
        margin + CORNER
    }
}

/// Paints the frame and shadow of a window `w` x `h` (frame included) whose top-left is (`x`,
/// `y`) in `fb`, a canvas of one plain colour (black or white: `fb::coverage`); its client
/// (inside `border`) is left as it is. `glass` is the window's glass without its reflection
/// (`w` x `h`), `at` the window's top-left on its screen of `screen` pixels (for the reflection).
#[allow(clippy::too_many_arguments)]
pub fn paint(fb: &mut Framebuffer, dpi: Dpi, x: i32, y: i32, w: i32, h: i32, glass: &Framebuffer, at: (i32, i32), screen: (i32, i32)) {
    let b = border(dpi);
    paint_around(fb, dpi, x, y, w, h, Rect::new(b, b, w - 2 * b, h - 2 * b), glass, at, screen);
}

/// The window's own pixels that DWM's frame leaves wholly to what is behind it (its round corners,
/// no glass under them), as (row, first column shown, last column shown + 1) for each row that has
/// any, in a window `w` x `h` at `dpi`.
pub fn cut_rows(dpi: Dpi, w: i32, h: i32) -> Vec<(i32, i32, i32)> {
    let frame = FRAMES[(dpi.quarters() - 4).clamp(0, 4) as usize].bytes();
    let [left, top, ..] = SHADOW;
    let glassless = |u: i32, v: i32| frame[4 * (grid(v, top, h) * GRID_W + grid(u, left, w)) as usize + 1] == 0;
    (0..h)
        .filter_map(|v| {
            let x0 = (0..w).find(|&u| !glassless(u, v)).unwrap_or(w);
            let x1 = (0..w).rev().find(|&u| !glassless(u, v)).map_or(0, |u| u + 1);
            (x0 > 0 || x1 < w).then_some((v, x0, x1))
        })
        .collect()
}

/// `paint` round a client of its own (`client`, from the window's corner) rather than the inside of
/// the frame: a window with a caption, the caption glass too (the 7 style's property sheets).
#[allow(clippy::too_many_arguments)]
pub fn paint_around(fb: &mut Framebuffer, dpi: Dpi, x: i32, y: i32, w: i32, h: i32, client: Rect, glass: &Framebuffer, at: (i32, i32), screen: (i32, i32)) {
    let b = border(dpi);
    let frame = FRAMES[(dpi.quarters() - 4).clamp(0, 4) as usize].bytes();
    let glow = GLOW.bytes();
    let reflection = super::glass::window_reflection(at.0 as f32 + w as f32 / 2.0, 0.9, screen.0, screen.1);
    let glow_at = |c: i32, r: i32| {
        if c < GLOW_W && r < GLOW_H { 0.75 * f32::from(glow[(r * GLOW_W + c) as usize]) / 255.0 } else { 0.0 }
    };
    let [left, top, right, bottom] = SHADOW;
    for v in -top..h + bottom {
        let band = band(v, h, b);
        for u in -left..w + right {
            let inside = (0..w).contains(&u) && (0..h).contains(&v);
            if inside && client.contains(u, v) {
                continue;
            }
            // A window's caption (round a client lower than the border; Windows 7's Taskbar and
            // Start Menu Properties, matched exactly on the VM): from the top's inner lines down to
            // the client's, glass as the frame's side is below its corner, with the sides' glow and
            // the reflection; the top's two inner lines then run just above the client.
            let caption = inside && client.y > b && v >= b - 2 && v < client.y - 2 && (b - 2..w - b + 2).contains(&u);
            let lines = inside && client.y > b && v >= client.y - 2 && v < client.y;
            let (gu, gv) = if caption { (b / 2, b + 2) } else if lines { (u, v - client.y + b) } else { (u, v) };
            let i = 4 * (grid(gv, top, h) * GRID_W + grid(gu, left, w)) as usize;
            let (beta, gamma, add, flag) =
                (f32::from(frame[i]) / 255.0, f32::from(frame[i + 1]) / 255.0, f32::from(frame[i + 2]), frame[i + 3]);
            let bg = fb.get(x + u, y + v);
            let ch = |shift: u32, glass: f32, white: f32| {
                let v = f32::from(((bg >> shift) & 255) as u8) * beta
                    + gamma * (1.0 - white) * glass
                    + add * (1.0 - white)
                    + 255.0 * white * (1.0 - beta);
                ((v + 0.5) as u32).min(255)
            };
            let colour = if inside {
                // The glass may be one colour not read yet (1x1, as a sheet starts
                // before its first read): that colour stands everywhere.
                let g = glass.get(u.clamp(0, (glass.width - 1).max(0)), v.clamp(0, (glass.height - 1).max(0)));
                let (grey, alpha) = if flag & 128 != 0 || caption { reflection(at.0 + u, at.1 + v) } else { (0.0, 0.0) };
                let lit = |shift: u32| f32::from(((g >> shift) & 255) as u8) * (1.0 - alpha) + grey;
                let side = if 2 * u < w { glow_at(u, v) } else { glow_at(w - 1 - u, v) };
                let white = f32::from(flag & 127) / 127.0 * (1.0 - (1.0 - side) * (1.0 - band));
                ch(16, lit(16), white) << 16 | ch(8, lit(8), white) << 8 | ch(0, lit(0), white)
            } else {
                ch(16, 0.0, 0.0) << 16 | ch(8, 0.0, 0.0) << 8 | ch(0, 0.0, 0.0)
            };
            fb.set(x + u, y + v, 0xFF00_0000 | colour);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The box of hidden icons at 96 and 192 DPI on a 1920x1080 screen, Twilight's glass over a
    /// black and a white screen (0, 39, 97 and 84, 131, 200): Windows 7's pixels (2026-12-09),
    /// within 2, in the shadow, on the lines, in the glass under the glow and the band.
    #[test]
    fn the_frame_is_windows_own() {
        type Seen = ((i32, i32), u32, u32);
        type Window = (i32, i32, i32, i32);
        let boxes: [(Dpi, Window, &[Seen]); 2] = [
            (Dpi::P100, (1705, 927, 113, 105), &[
                ((117, 30), 0x000000, 0x9F9F9F),
                ((-3, 40), 0x000000, 0xB4B4B4),
                ((20, -2), 0x000000, 0xA9A9A9),
                ((0, 20), 0x000813, 0x111A28),
                ((1, 20), 0xE9ECF1, 0xF0F4FA),
                ((4, 2), 0xC2CBD9, 0xD6E1F1),
                ((56, 4), 0x677FA1, 0x99B6DE),
                ((56, 6), 0xBCC7D5, 0xD2DEF0),
                ((2, 52), 0x647C9E, 0x97B3DD),
                ((110, 30), 0x6D83A5, 0x9DB8E0),
                ((6, 101), 0x45618B, 0x82A5D7),
                ((7, 40), 0x0E1F37, 0x324664),
                ((56, 103), 0xCFD7E1, 0xDFE8F5),
            ]),
            (Dpi::P200, (1499, 764, 236, 228), &[
                ((240, 30), 0x000000, 0x9F9F9F),
                ((4, 2), 0xC1CAD8, 0xD5E0F1),
                ((118, 4), 0x536D94, 0x8BABDA),
                ((118, 11), 0xB0BCCE, 0xCAD8ED),
                ((2, 114), 0x314F7E, 0x7398CF),
                ((233, 30), 0x6A80A0, 0x99B3DA),
                ((11, 224), 0x00265F, 0x5280C3),
                ((12, 40), 0x0E1F37, 0x324664),
                ((118, 226), 0xCCD4DF, 0xDCE5F3),
            ]),
        ];
        for (dpi, (x, y, w, h), seen) in boxes {
            let [left, top, right, bottom] = SHADOW;
            for (canvas, glass, pick) in [(0xFF00_0000, 0xFF00_2761, 1), (0xFFFF_FFFF, 0xFF54_83C8, 2)] {
                let mut fb = Framebuffer::new(w + left + right, h + top + bottom, canvas);
                paint(&mut fb, dpi, left, top, w, h, &Framebuffer::new(w, h, glass), (x, y), (1920, 1080));
                for &((u, v), black, white) in seen {
                    let (got, want) = (fb.get(left + u, top + v), if pick == 1 { black } else { white });
                    let off = [16, 8, 0].iter().map(|s| ((got >> s) & 255).abs_diff((want >> s) & 255)).max().unwrap();
                    assert!(off <= 2, "{dpi:?} ({u}, {v}) over {canvas:08X}: {:06X}, Windows {want:06X}", got & 0xFF_FFFF);
                }
            }
        }
    }

    /// The band stretches from row `border - 1` to its end row and leaves its last two under it.
    #[test]
    fn the_band_ends_where_windows_ended_it() {
        // Ends measured (the row of its value 75): 100 rows at 8 -> 27, 137 at 11 -> 38, 185 at
        // 11 -> 50, 250 at 12 -> 67, 228 at 13 -> 62.
        for (h, b, end) in [(100, 8, 27), (137, 11, 38), (185, 11, 50), (250, 12, 67), (228, 13, 62)] {
            assert_eq!((band(end, h, b) * 255.0).round(), 75.0, "{h} rows, frame {b}");
            assert_eq!((band(end + 1, h, b) * 255.0).round(), 3.0);
            assert_eq!(band(end + 3, h, b), 0.0);
            assert_eq!(band(b - 2, h, b), 0.0);
        }
    }
}
