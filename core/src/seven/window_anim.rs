//! Windows 7's windows opening and closing (DWM's animation; measured 2026-12-10 on a clone of the contributor's VM:
//! Taskbar and Start Menu Properties, full-screen films at about 25 to 30 frames a second): opening,
//! the window grows from 0.9 of its size to its own and fades in, both linearly, over about 160 ms
//! (films: 145 at 96 DPI, 170 at 200%), about its middle column and a point a fifth of the way down
//! (films: 23% and 17%); closing, it shrinks to about 0.93,
//! slowly at first (by the square of the time), towards a point 77% of the way down, and fades out
//! late (1 - t^6), over about 190 ms. PROVISIONAL: two films of the opening, one of the closing (at
//! 200%), at the contributor's VM's pace.

use crate::fb::Framebuffer;

pub const OPEN_MS: u64 = 160;
pub const CLOSE_MS: u64 = 190;

/// How the window shows `ms` into its opening (or closing): its scale, how opaque it is (0 to 1)
/// and the share of its height its scale is about. None: the animation is over.
pub fn look(opening: bool, ms: u64) -> Option<(f32, f32, f32)> {
    let total = if opening { OPEN_MS } else { CLOSE_MS };
    if ms >= total {
        return None;
    }
    let p = ms as f32 / total as f32;
    Some(if opening { (0.9 + 0.1 * p, p, 0.2) } else { (1.0 - 0.07 * p * p, 1.0 - p.powi(6), 0.77) })
}

/// `src` (straight colours, its alpha the window's shape) drawn at `scale` about its middle column
/// and `down` of its height, in a picture of its own size (bilinear, edges see-through).
pub fn scaled(src: &Framebuffer, scale: f32, down: f32) -> Framebuffer {
    let (w, h) = (src.width, src.height);
    let mut out = Framebuffer::new(w, h, 0);
    let (cx, cy) = (w as f32 / 2.0, h as f32 * down);
    let pixel = |x: i32, y: i32| if x < 0 || y < 0 || x >= w || y >= h { 0 } else { src.get(x, y) };
    for y in 0..h {
        let sy = (y as f32 + 0.5 - cy) / scale + cy - 0.5;
        let (y0, fy) = (sy.floor() as i32, sy - sy.floor());
        for x in 0..w {
            let sx = (x as f32 + 0.5 - cx) / scale + cx - 0.5;
            let (x0, fx) = (sx.floor() as i32, sx - sx.floor());
            let taps = [(pixel(x0, y0), (1.0 - fx) * (1.0 - fy)), (pixel(x0 + 1, y0), fx * (1.0 - fy)), (pixel(x0, y0 + 1), (1.0 - fx) * fy), (pixel(x0 + 1, y0 + 1), fx * fy)];
            // Premultiplied while mixed, so see-through neighbours add no colour.
            let mut acc = [0f32; 4];
            for (p, wt) in taps {
                let a = (p >> 24) as f32 * wt;
                acc[3] += a;
                for (k, shift) in [16, 8, 0].into_iter().enumerate() {
                    acc[k] += ((p >> shift) & 255) as f32 * a;
                }
            }
            if acc[3] > 0.0 {
                let ch = |v: f32| ((v / acc[3] + 0.5) as u32).min(255);
                out.set(x, y, ((acc[3] + 0.5) as u32).min(255) << 24 | ch(acc[0]) << 16 | ch(acc[1]) << 8 | ch(acc[2]));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_grows_and_fades_in_closing_shrinks_and_fades_out() {
        assert_eq!(look(true, 0), Some((0.9, 0.0, 0.2)));
        assert_eq!(look(true, OPEN_MS), None);
        let (s, a, _) = look(false, CLOSE_MS / 2).unwrap();
        assert!(s > 0.98 && a > 0.98);
        assert_eq!(look(false, CLOSE_MS), None);
    }

    #[test]
    fn at_its_own_size_the_picture_is_unchanged() {
        let mut src = Framebuffer::new(5, 4, 0xFF10_2030);
        src.set(2, 1, 0xFFFF_FFFF);
        src.set(0, 0, 0);
        assert_eq!(scaled(&src, 1.0, 0.17).pixels, src.pixels);
        // Smaller: the edges see-through, the middle still the colour.
        let small = scaled(&Framebuffer::new(20, 20, 0xFF10_2030), 0.5, 0.5);
        assert_eq!(small.get(0, 0) >> 24, 0);
        assert_eq!(small.get(10, 10), 0xFF10_2030);
    }
}
