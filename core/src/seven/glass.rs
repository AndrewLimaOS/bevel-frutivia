//! Windows 7's Aero glass: what the Desktop Window Manager drew behind the taskbar and the Start
//! menu (the 7 style's Aero look). Measured on Windows 7 Ultimate SP1 (6.1.7601) in a virtual
//! machine with 3D acceleration, 2026-12-08, over backgrounds of known pixels:
//!
//! - **The colour.** Over a plain background `b` the glass is, per channel,
//!   `b * blur + C * color + C * Y(b) * afterglow` (the three balances in hundredths, as DWM's
//!   settings `ColorizationBlurBalance`, `ColorizationColorBalance` and
//!   `ColorizationAfterglowBalance` hold them; `C` the colour `ColorizationColor`, which is also
//!   the afterglow's; `Y` the background's luma with the Rec. 709 weights, 0 to 1). Exact on
//!   black, white, red, green, blue, grey 128 and (64, 128, 192): every channel to the unit.
//! - **The blur.** Before that formula the background is blurred: 15 rows (the same at every
//!   row), and 21 columns that depend on the column's place in fours from the region's left
//!   (`ACROSS`; Windows blurs across at a quarter of the width). Read from single white lines on
//!   black at every phase; checked over random 5x3 blocks under the bar: within one unit for 85%
//!   of the pixels, never more than 6, no bias. At the screen's edges the edge pixel repeats.
//!   On a screen whose width is not a multiple of four Windows darkened its first 8 columns a
//!   little more (seen at 1349 wide, not at 1920): not done here.
//! - **The colours** (`PRESETS`): Window Color and Appearance's sixteen, each saved and read back
//!   from DWM's settings.
//! - **Enable transparency cleared** (`Colorization::opaque`): one colour, the same over black and
//!   over white. DWM's colour share is then `(alpha / 2.55 - 10) * 4 / 3`, cut to a whole number
//!   (exact for the sixteen and ten intensities of Sky), and the colour is that share of the way
//!   from grey 223 to the colour: 77 of the 78 channels of those 26 captures exact, one 1 off.
//! - **The reflection** (`reflect`): over the glass in both, under the theme's pictures, DWM lays
//!   its glass reflection (the theme's DWMWindow part 40: streaks of white and of black), stretched
//!   over the whole screen, at three quarters of its alpha (Windows 7's reflection intensity 50,
//!   the one it writes). Over the captures: within one unit for 99% of the channels, 0.15 on
//!   average; with it the opaque captures fit within 3 along a whole row.
//!
//! The pictures Windows lays over the glass (the theme's composited parts) are the callers'.

use crate::art::{Look, Pic};
use crate::fb::Framebuffer;
use crate::scale::Scale;

/// The glass reflection (aero.msstyles' DWM atlas, DWMWindow part 40): 802 x 604, a grey and its
/// alpha for each pixel.
const REFLECTION_W: i32 = 802;
const REFLECTION_H: i32 = 604;
const REFLECTION: Pic = crate::art::pic_exactly::<{ 802 * 604 * 2 }>("seven/glass-reflection", Look::Win7);

/// How far the blur reaches: columns on each side, rows above and below.
pub const REACH_X: i32 = 10;
pub const REACH_Y: i32 = 7;

/// The blur down a column: offsets -7..=7 (a single white row's spread, out of 201).
const DOWN: [i32; 15] = [2, 3, 7, 11, 16, 22, 26, 27, 26, 22, 16, 11, 7, 3, 2];

/// The blur across a row, for a column `x % 4 == i` from the region's left: offsets -10..=10.
const ACROSS: [[i32; 21]; 4] = [
    [0, 1, 2, 4, 7, 11, 14, 17, 20, 22, 22, 21, 19, 15, 11, 7, 4, 2, 1, 0, 0],
    [0, 1, 1, 3, 6, 9, 13, 18, 22, 24, 25, 24, 19, 15, 10, 6, 3, 1, 0, 0, 0],
    [0, 0, 1, 3, 6, 10, 15, 20, 23, 25, 25, 21, 18, 13, 9, 6, 3, 1, 1, 0, 0],
    [0, 1, 2, 4, 7, 11, 15, 18, 21, 23, 22, 20, 17, 14, 10, 7, 4, 2, 1, 0, 0],
];

/// Windows 7's window colour, as DWM's settings hold it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colorization {
    /// `0xAARRGGBB`: the colour, its alpha the intensity.
    pub color: u32,
    /// The colour's, the afterglow's and the blurred background's shares, in hundredths.
    pub color_balance: u8,
    pub afterglow_balance: u8,
    pub blur_balance: u8,
}

/// Window Color and Appearance's sixteen colours, in its order (two rows of eight), with the
/// values Windows 7 saved for each.
pub const PRESETS: [(&str, Colorization); 16] = [
    ("Sky", preset(0x6B74_B8FC, 8, 43, 49)),
    ("Twilight", preset(0xA800_46AD, 56, 11, 33)),
    ("Sea", preset(0x8032_CDCD, 24, 32, 44)),
    ("Leaf", preset(0x6614_A600, 5, 45, 50)),
    ("Lime", preset(0x6697_D937, 5, 45, 50)),
    ("Sun", preset(0x54FA_DC0E, 5, 35, 60)),
    ("Pumpkin", preset(0x80FF_9C00, 24, 32, 44)),
    ("Ruby", preset(0xA8CE_0F0F, 56, 11, 33)),
    ("Fuchsia", preset(0x66FF_0099, 5, 45, 50)),
    ("Blush", preset(0x70FC_C7F8, 12, 40, 48)),
    ("Violet", preset(0x856E_3BA1, 29, 29, 42)),
    ("Lavender", preset(0x528D_5A94, 5, 34, 61)),
    ("Taupe", preset(0x6698_844C, 5, 45, 50)),
    ("Chocolate", preset(0xA84F_1B1B, 56, 11, 33)),
    ("Slate", preset(0x8055_5555, 24, 32, 44)),
    ("Frost", preset(0x54FC_FCFC, 5, 35, 60)),
];

const fn preset(color: u32, color_balance: u8, afterglow_balance: u8, blur_balance: u8) -> Colorization {
    Colorization { color, color_balance, afterglow_balance, blur_balance }
}

impl Default for Colorization {
    /// Sky, Windows 7's own.
    fn default() -> Colorization {
        PRESETS[0].1
    }
}

impl Colorization {
    /// The preset named `name` (any case), as settings.txt says it.
    pub fn named(name: &str) -> Option<Colorization> {
        PRESETS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|&(_, c)| c)
    }

    /// The preset's name, if this is one.
    pub fn name(&self) -> Option<&'static str> {
        PRESETS.iter().find(|(_, c)| c == self).map(|&(n, _)| n)
    }

    /// The glass with Enable transparency cleared, before its reflection: opaque, the background
    /// unseen.
    pub fn opaque(&self) -> u32 {
        let share = ((f64::from(self.color >> 24) * 100.0 / 255.0 - 10.0) * 4.0 / 3.0).clamp(0.0, 100.0) as i32;
        let ch = |v: u32| (223.0 + f64::from(share) * (f64::from(v & 255) - 223.0) / 100.0).round() as u32;
        0xFF00_0000 | ch(self.color >> 16) << 16 | ch(self.color >> 8) << 8 | ch(self.color)
    }

    /// The glass over one blurred background pixel (`[r, g, b]`, 0..255), rounded; the colour's
    /// parts worked out once (the glass runs it for every pixel).
    fn mixer(&self) -> impl Fn([f32; 3]) -> u32 {
        let rgb = [(self.color >> 16) & 255, (self.color >> 8) & 255, self.color & 255].map(|v| v as f32);
        let (cb, ab, bb) =
            (f32::from(self.color_balance), f32::from(self.afterglow_balance), f32::from(self.blur_balance));
        let (tint, glow) = (rgb.map(|v| v * cb / 100.0), rgb.map(|v| v * ab / 100.0 / 255.0));
        move |b: [f32; 3]| {
            let luma = 0.2126 * b[0] + 0.7152 * b[1] + 0.0722 * b[2];
            // Rounded by adding a half (all of it is positive): `round` is a slow call without SSE4.1.
            let ch = |i: usize| ((b[i] * bb / 100.0 + tint[i] + glow[i] * luma + 0.5) as u32).min(255);
            0xFF00_0000 | ch(0) << 16 | ch(1) << 8 | ch(2)
        }
    }
}

/// Lays DWM's reflection over `glass`, a region whose top-left is (`x0`, `y0`) on a screen
/// `screen_w` x `screen_h` (the picture is stretched over the whole screen, the nearest pixel).
pub fn reflect(glass: &mut Framebuffer, x0: i32, y0: i32, screen_w: i32, screen_h: i32) {
    if screen_w <= 0 || screen_h <= 0 {
        return;
    }
    let tex = REFLECTION.bytes();
    let nearest = |v: i32, from: i32, to: i32| ((2 * v * to + from) / (2 * from)).clamp(0, to - 1);
    for y in 0..glass.height {
        let ty = nearest(y0 + y, screen_h, REFLECTION_H);
        for x in 0..glass.width {
            let i = 2 * (ty * REFLECTION_W + nearest(x0 + x, screen_w, REFLECTION_W)) as usize;
            let (grey, a) = (f32::from(tex[i]), f32::from(tex[i + 1]) * 0.75 / 255.0);
            let p = glass.get(x, y);
            let ch = |v: u32| ((v & 255) as f32 * (1.0 - a) + grey * a + 0.5) as u32;
            glass.set(x, y, 0xFF00_0000 | ch(p >> 16) << 16 | ch(p >> 8) << 8 | ch(p));
        }
    }
}

/// DWM's reflection at pixel (`x`, `y`) of a `screen_w` x `screen_h` screen, stretched as `reflect`
/// lays it: the texel's grey and alpha (Aero Peek's sheets lay it whole).
pub(super) fn reflection_texel(x: i32, y: i32, screen_w: i32, screen_h: i32) -> (u8, u8) {
    let nearest = |v: i32, from: i32, to: i32| ((2 * v * to + from) / (2 * from.max(1))).clamp(0, to - 1);
    let i = 2 * (nearest(y, screen_h, REFLECTION_H) * REFLECTION_W + nearest(x, screen_w, REFLECTION_W)) as usize;
    let tex = REFLECTION.bytes();
    (tex[i], tex[i + 1])
}

/// DWM's reflection over a window's glass (measured 2026-12-09 on glass sheets: six windows on a
/// 3024x1608 screen, two on a 1920x1080 one, within half a unit rms): the bar's picture stretched
/// over the screen as for the bar, but moved across by an eighth of the window centre's distance
/// from the screen's middle, read between its pixels (bilinear), at `strength` of its alpha (0.9
/// over a frame; 0.75 under the Start menu). For a window whose middle is column `centre` of a
/// `screen_w` x `screen_h` screen: at each screen pixel, the grey times its alpha (0..255) and the
/// alpha (0..1) to lay over the glass.
pub fn window_reflection(centre: f32, strength: f32, screen_w: i32, screen_h: i32) -> impl Fn(i32, i32) -> (f32, f32) {
    let tex = REFLECTION.bytes();
    let (sw, sh) = (screen_w.max(1) as f32, screen_h.max(1) as f32);
    let shift = (centre - sw / 2.0) / 8.0;
    let at = move |u: i32, v: i32| {
        let i = 2 * (v.clamp(0, REFLECTION_H - 1) * REFLECTION_W + u.clamp(0, REFLECTION_W - 1)) as usize;
        let a = f32::from(tex[i + 1]) / 255.0;
        (f32::from(tex[i]) * a, a)
    };
    move |x: i32, y: i32| {
        let u = (x as f32 - shift) * REFLECTION_W as f32 / sw - 0.5;
        let v = y as f32 * REFLECTION_H as f32 / sh - 0.5;
        let (u0, v0) = (u.floor(), v.floor());
        let (fu, fv) = (u - u0, v - v0);
        let (u0, v0) = (u0 as i32, v0 as i32);
        let (p, q, r, s) = (at(u0, v0), at(u0 + 1, v0), at(u0, v0 + 1), at(u0 + 1, v0 + 1));
        let mix = |p: f32, q: f32, r: f32, s: f32| ((p * (1.0 - fu) + q * fu) * (1.0 - fv) + (r * (1.0 - fu) + s * fu) * fv) * strength;
        (mix(p.0, q.0, r.0, s.0), mix(p.1, q.1, r.1, s.1))
    }
}

/// The glass of a `w` x `h` region whose top-left is (`x0`, `y0`) in `behind`, the screen's
/// pixels around it: `behind` should reach `REACH_X` columns and `REACH_Y` rows past the region
/// wherever the screen goes on (past `behind`'s own edges its edge pixels repeat, as Windows
/// repeats the screen's). The blur's columns go by fours from the region's left.
pub fn glass(behind: &Framebuffer, x0: i32, y0: i32, w: i32, h: i32, c: &Colorization) -> Framebuffer {
    let mut out = Framebuffer::new(w.max(0), h.max(0), 0xFF00_0000);
    if w <= 0 || h <= 0 || behind.width <= 0 || behind.height <= 0 {
        return out;
    }
    let (w_, cols) = (w as usize, (w + 2 * REACH_X) as usize);
    let down_total: i32 = DOWN.iter().sum();
    // The columns the blur across needs, and the rows the blur down reads, one plane a channel
    // (edge pixels repeat). In f32, which SSE2 multiplies four at a time, and exact: every sum
    // is a whole number below 2^24.
    let xs: Vec<i32> = (0..cols as i32).map(|i| (x0 - REACH_X + i).clamp(0, behind.width - 1)).collect();
    let rows: Vec<[Vec<f32>; 3]> = (y0 - REACH_Y..y0 + h + REACH_Y)
        .map(|y| {
            let y = y.clamp(0, behind.height - 1);
            [16, 8, 0].map(|shift| xs.iter().map(|&x| ((behind.get(x, y) >> shift) & 255) as f32).collect())
        })
        .collect();
    // The blur across, its weight for each tap and column (the kernel goes by the column's phase).
    let weights: Vec<Vec<f32>> =
        (0..ACROSS[0].len()).map(|k| (0..w_).map(|x| ACROSS[x % 4][k] as f32).collect()).collect();
    let shares: [f32; 4] = std::array::from_fn(|p| 1.0 / (ACROSS[p].iter().sum::<i32>() * down_total) as f32);
    let mix = c.mixer();
    let (mut column, mut across) = (vec![0f32; cols], [vec![0f32; w_], vec![0f32; w_], vec![0f32; w_]]);
    for y in 0..h as usize {
        // Down first (sums of weights times 0..255), then across.
        for (ch, acc) in across.iter_mut().enumerate() {
            column.fill(0.0);
            for (k, &wt) in DOWN.iter().enumerate() {
                for (a, &p) in column.iter_mut().zip(&rows[y + k][ch]) {
                    *a += wt as f32 * p;
                }
            }
            acc.fill(0.0);
            for (k, kw) in weights.iter().enumerate() {
                for ((a, &wt), &p) in acc.iter_mut().zip(kw).zip(&column[k..]) {
                    *a += wt * p;
                }
            }
        }
        for x in 0..w_ {
            out.set(x as i32, y as i32, mix([0, 1, 2].map(|ch| across[ch][x] * shares[x % 4])));
        }
    }
    out
}

/// How far the blur reaches on the screen round a picture drawn at 1x and enlarged by `factor`
/// (`glass_enlarged`): `REACH_X` and `REACH_Y` of its 1x pixels, in whole screen pixels.
pub const fn reach_on_screen(factor: Scale) -> (i32, i32) {
    let q = factor.quarters();
    ((REACH_X * q + 3) / 4, (REACH_Y * q + 3) / 4)
}

/// For each of `n` 1x pixels along one axis, the screen pixels it covers and how much of each (its
/// share of the pixel, a quarter-pixel at a time): pixel `u` covers the quarter-pixels from `o4 + u
/// * q` to `o4 + (u + 1) * q` (`q` the factor in quarters, `o4` where pixel 0 begins); a screen
/// pixel past the picture `len` long is its edge pixel (as Windows repeats the screen's edge).
fn taps(o4: i32, q: i32, n: i32, len: i32) -> Vec<Vec<(usize, f32)>> {
    (0..n)
        .map(|u| {
            let (a, b) = (o4 + u * q, o4 + (u + 1) * q);
            let mut t = Vec::new();
            let mut j = a.div_euclid(4);
            while 4 * j < b {
                let share = (b.min(4 * j + 4) - a.max(4 * j)) as f32 / q as f32;
                t.push((j.clamp(0, len - 1) as usize, share));
                j += 1;
            }
            t
        })
        .collect()
}

/// The screen `src` reduced to the 1x pixels of a picture enlarged by `factor`: each of the `w` x
/// `h` 1x pixels the average of the screen pixels it covers, by area (at a whole factor a plain box
/// average of factor x factor pixels; between whole numbers the screen pixels it shares, by their
/// share). 1x pixel (0, 0) begins at `origin` in quarter-pixels of `src` (it may lie outside: the
/// edge pixels repeat). The work is one pass over the screen pixels read, as the read itself.
pub fn reduce(src: &Framebuffer, factor: Scale, origin: (i32, i32), w: i32, h: i32) -> Framebuffer {
    let mut out = Framebuffer::new(w.max(0), h.max(0), 0xFF00_0000);
    if src.width <= 0 || src.height <= 0 || w <= 0 || h <= 0 {
        return out;
    }
    let q = factor.quarters();
    let (across, down) = (taps(origin.0, q, w, src.width), taps(origin.1, q, h, src.height));
    // Each screen row used, reduced across once (a row serves the 1x rows it lies under).
    let mut rows: Vec<Option<[Vec<f32>; 3]>> = vec![None; src.height as usize];
    let across_row = |y: usize| -> [Vec<f32>; 3] {
        [16, 8, 0].map(|shift| {
            across
                .iter()
                .map(|t| t.iter().map(|&(x, s)| ((src.get(x as i32, y as i32) >> shift) & 255) as f32 * s).sum())
                .collect()
        })
    };
    for (v, t) in down.iter().enumerate() {
        let mut sum = [vec![0f32; w as usize], vec![0f32; w as usize], vec![0f32; w as usize]];
        for &(y, s) in t {
            let row = rows[y].get_or_insert_with(|| across_row(y));
            for (acc, ch) in sum.iter_mut().zip(row.iter()) {
                for (a, &p) in acc.iter_mut().zip(ch) {
                    *a += p * s;
                }
            }
        }
        let [r, g, b] = &sum;
        for (u, ((r, g), b)) in r.iter().zip(g).zip(b).enumerate() {
            // Rounded by adding a half (all of it is positive), as the glass rounds.
            let ch = |s: f32| ((s + 0.5) as u32).min(255);
            out.set(u as i32, v as i32, 0xFF00_0000 | ch(*r) << 16 | ch(*g) << 8 | ch(*b));
        }
    }
    out
}

/// Aero's glass for a picture drawn at 1x and enlarged by `factor` (the 7 style above size 2): the
/// screen `around`, read round it, reduced to the picture's own 1x pixels (`reduce`), with the
/// blur's reach of 1x pixels round it, then blurred and coloured exactly as at 100% (`glass`), `w`
/// x `h` 1x pixels, for the picture to be enlarged with the rest. The region's top-left is `at` in
/// `around` (screen pixels). No blur runs at the screen's size: its cost does not grow with the
/// factor. At 1x this is `glass` itself.
pub fn glass_enlarged(around: &Framebuffer, at: (i32, i32), w: i32, h: i32, factor: Scale, c: &Colorization) -> Framebuffer {
    let q = factor.quarters();
    if q == 4 {
        return glass(around, at.0, at.1, w, h, c);
    }
    let origin = (4 * at.0 - REACH_X * q, 4 * at.1 - REACH_Y * q);
    let small = reduce(around, factor, origin, w + 2 * REACH_X, h + 2 * REACH_Y);
    glass(&small, REACH_X, REACH_Y, w, h, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture made of 2x2 blocks (a 1x picture enlarged 2x) reduced at factor 2 and blurred is
    /// the 100% glass of the 1x picture, pixel for pixel: in the middle and at the screen's edges
    /// (where the edge pixels repeat).
    #[test]
    fn the_glass_reduced_at_factor_two_is_the_100_percent_glass() {
        let mut small = Framebuffer::new(70, 40, 0);
        for (i, p) in small.pixels.iter_mut().enumerate() {
            *p = 0xFF00_0000 | ((i * 2654435761) as u32 & 0x00FF_FFFF);
        }
        let big = crate::scale::upscale(&small, 2);
        let c = Colorization::default();
        for (x, y, w, h) in [(14, 9, 33, 14), (0, 26, 70, 14), (0, 0, 21, 12)] {
            let whole = glass(&small, x, y, w, h, &c);
            let reduced = glass_enlarged(&big, (2 * x, 2 * y), w, h, Scale::whole(2), &c);
            assert_eq!(reduced, whole, "region {x},{y} {w}x{h}");
        }
        // The reduction alone: the blocks give the 1x picture back.
        assert_eq!(reduce(&big, Scale::whole(2), (0, 0), 70, 40), small);
    }

    /// Between whole numbers each 1x pixel is the screen pixels it covers by their share: a picture
    /// of one colour stays that colour; at 1.5 a 1x pixel over a black and a white column half each
    /// is their mean.
    #[test]
    fn a_quarter_factor_reduces_by_area() {
        let plain = Framebuffer::new(30, 9, 0xFF40_80C0);
        assert!(reduce(&plain, Scale::from_quarters(11), (0, 0), 10, 3).pixels.iter().all(|&p| p == 0xFF40_80C0));
        // At 1.5 pixel 0 covers columns 0 and half of 1; pixel 1 the other half of 1 and 2.
        let mut stripes = Framebuffer::new(3, 1, 0xFF00_0000);
        stripes.set(1, 0, 0xFFFF_FFFF);
        let r = reduce(&stripes, Scale::from_quarters(6), (0, 0), 2, 1);
        assert_eq!((r.get(0, 0), r.get(1, 0)), (0xFF55_5555, 0xFF55_5555));
        assert_eq!(reach_on_screen(Scale::ONE), (REACH_X, REACH_Y));
        assert_eq!(reach_on_screen(Scale::from_quarters(11)), (28, 20));
    }

    /// A window's frame strips blurred alone are the whole window's glass there, when each starts
    /// on a column of the same phase (`properties_window` blurs only the strips).
    #[test]
    fn a_strip_of_glass_is_the_whole_glass_there() {
        let mut behind = Framebuffer::new(90, 70, 0xFF20_4060);
        for (i, p) in behind.pixels.iter_mut().enumerate() {
            *p = 0xFF00_0000 | ((i * 2654435761) as u32 & 0x00FF_FFFF);
        }
        let c = Colorization::default();
        let whole = glass(&behind, 12, 9, 60, 50, &c);
        let strip = glass(&behind, 12 + 44, 9 + 20, 16, 10, &c);
        for y in 0..10 {
            for x in 0..16 {
                assert_eq!(strip.get(x, y), whole.get(44 + x, 20 + y));
            }
        }
    }

    fn plain(color: u32) -> Framebuffer {
        Framebuffer::new(60, 40, color)
    }

    /// The captures over plain colours (Sky, 1920x955, the bar's clear middle).
    #[test]
    fn the_glass_over_plain_colours_is_windows_own() {
        let sky = Colorization::default();
        let cases = [
            (0xFF00_0000, 0xFF09_0F14),
            (0xFFFF_FFFF, 0xFFB8_DBFD),
            (0xFFFF_0000, 0xFF91_202B),
            (0xFF00_FF00, 0xFF2D_C462),
            (0xFF00_00FF, 0xFF0D_1499),
            (0xFF80_8080, 0xFF61_7589),
            (0xFF40_80C0, 0xFF40_72A5),
        ];
        for (behind, seen) in cases {
            let g = glass(&plain(behind), 10, 7, 40, 26, &sky);
            assert!(g.pixels.iter().all(|&p| p == seen), "{behind:08X}: {:08X}, Windows {seen:08X}", g.get(0, 0));
        }
    }

    /// A white line across a black background spreads as Windows spread it (the green channel of
    /// the captures, the line at each row of the bar, and down columns at each phase).
    #[test]
    fn a_line_spreads_as_windows_blurred_it() {
        let sky = Colorization::default();
        let mut behind = plain(0xFF00_0000);
        for x in 0..60 {
            behind.set(x, 20, 0xFFFF_FFFF);
        }
        let g = glass(&behind, 10, 0, 40, 40, &sky);
        let green: Vec<i32> = (13..28).map(|y| ((g.get(20, y) >> 8) & 255) as i32 - 15).collect();
        assert_eq!(green, [2, 3, 7, 11, 16, 22, 26, 27, 26, 22, 16, 11, 7, 3, 2]);
        let mut behind = Framebuffer::new(80, 40, 0xFF00_0000);
        for y in 0..40 {
            behind.set(40, y, 0xFFFF_FFFF);
        }
        // The line at column 30 of a region starting at 10: phase 2 (seen at x = 662 on screen).
        let g = glass(&behind, 10, 0, 60, 40, &sky);
        let green: Vec<i32> = (20..41).map(|x| ((g.get(x, 20) >> 8) & 255) as i32 - 15).collect();
        let seen = [0, 0, 1, 2, 4, 6, 9, 14, 19, 24, 25, 23, 20, 18, 15, 11, 7, 3, 1, 1, 0];
        assert!(green.iter().zip(seen).all(|(a, b)| (a - b).abs() <= 1), "{green:?}");
    }

    /// The captures with Enable transparency cleared (1349x715, the bar's row 10 from x 400 to
    /// 1000, the reflection taken out), in the order of `PRESETS`.
    #[test]
    fn the_opaque_colours_are_windows_own_within_one() {
        let seen: [u32; 16] = [
            0xB2CFEB, 0x3A6EBA, 0x83D5D5, 0x8EC886, 0xC2DD9C, 0xE7DEA0, 0xF0BB69, 0xD24545, 0xEC86C3, 0xECD4EA,
            0xA083BC, 0xC7B8C9, 0xC3BBA4, 0x744E4E, 0x969696, 0xE8E8E8,
        ];
        for ((name, c), seen) in PRESETS.iter().zip(seen) {
            let got = c.opaque();
            for shift in [16, 8, 0] {
                let (a, b) = ((got >> shift) & 255, (seen >> shift) & 255);
                assert!(a.abs_diff(b) <= 1, "{name}: {got:06X}, Windows {seen:06X}");
            }
        }
    }

    /// Sky's glass over black on a 1349x715 screen, the bar's row 20 (screen row 695): a white
    /// streak at x 700, a black one at 445, none at 740 (the captures after the reflection showed).
    #[test]
    fn the_reflection_lies_as_windows_laid_it() {
        for (x, seen) in [(700, 0xFF17_1C21), (445, 0xFF09_0E13), (740, 0xFF09_0F14)] {
            let mut g = Framebuffer::new(1, 1, 0xFF09_0F14);
            reflect(&mut g, x, 695, 1349, 715);
            assert_eq!(g.get(0, 0), seen, "x {x}: {:08X}", g.get(0, 0));
        }
    }

    #[test]
    fn the_presets_are_found_by_name() {
        assert_eq!(Colorization::named("twilight").map(|c| c.color), Some(0xA800_46AD));
        assert_eq!(Colorization::named("Frost").and_then(|c| c.name()), Some("Frost"));
        assert!(
            PRESETS
                .iter()
                .all(|(_, c)| u32::from(c.color_balance) + u32::from(c.afterglow_balance) + u32::from(c.blur_balance)
                    == 100)
        );
    }
}
