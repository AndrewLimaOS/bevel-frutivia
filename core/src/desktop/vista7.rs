//! The Vista/7 desktop's painting: an aurora wallpaper recreated by code (never
//! Microsoft's picture), the own icons drawn by code at the size shown, the person's
//! items with today's pictures read from Windows at that size, white labels over a soft
//! shadow, and the translucent rounded selection Vista and 7 drew. The model (which
//! icons, where they lie, selection, dragging, renaming) is `desktop_icons`'
//! `Desktop::new_later`; this module only paints it, straight at the screen's own
//! pixels as the XP desktop is painted (`crate::xp_desktop`), the labels at 1x enlarged
//! with the look.
//!
//! Nothing here is measured on a reference PC (there is none for Vista/7 in the
//! project): the geometry, colors and pictures are PROVISIONAL recreations in the
//! spirit of those desktops, not copies of Microsoft's assets.

use crate::desktop_icons::{Desktop, Picture as Shown, System};
use crate::display::Picture;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::scale::{Scale, Way};
use crate::text::Font;
use crate::theme::{BarStyle, Theme};

/// The desktop color behind the wallpaper (a deep blue; shown only where no screen is).
pub const DESKTOP: u32 = 0xFF0B_3556;

/// A `display::Choice` wallpaper name meaning: the era asset pack's wallpaper,
/// handed to `ground` as its read picture (never a file name).
pub const ERA_PACK_WALLPAPER: &str = "@era-pack";

type Rgb = (f64, f64, f64);

fn mix_rgb(a: Rgb, b: Rgb, t: f64) -> Rgb {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
}

fn px(c: Rgb) -> u32 {
    let v = |x: f64| (x.round().clamp(0.0, 255.0)) as u32;
    0xFF00_0000 | v(c.0) << 16 | v(c.1) << 8 | v(c.2)
}

/// The era's wallpaper recreated by code for one screen of `w` x `h`: a blue gradient
/// with aurora ribbons and a soft glow, Vista's darker and greener, 7's brighter.
/// Our own drawing, in the spirit of theirs; no Microsoft picture is used or copied.
pub fn wallpaper(style: BarStyle, w: i32, h: i32) -> Framebuffer {
    let mut fb = Framebuffer::new(w.max(0), h.max(0), DESKTOP);
    if w <= 0 || h <= 0 {
        return fb;
    }
    let vista = style == BarStyle::Vista;
    let (top, mid, bottom): (Rgb, Rgb, Rgb) = if vista {
        ((6.0, 38.0, 66.0), (10.0, 84.0, 110.0), (4.0, 30.0, 52.0))
    } else {
        ((18.0, 78.0, 150.0), (38.0, 128.0, 196.0), (12.0, 62.0, 122.0))
    };
    let ribbon: Rgb = if vista { (64.0, 210.0, 190.0) } else { (140.0, 220.0, 250.0) };
    let ribbon2: Rgb = if vista { (40.0, 150.0, 220.0) } else { (90.0, 190.0, 120.0) };
    let (wf, hf) = (f64::from(w), f64::from(h));
    for y in 0..h {
        let v = f64::from(y) / hf.max(1.0);
        let base = if v < 0.55 { mix_rgb(top, mid, v / 0.55) } else { mix_rgb(mid, bottom, (v - 0.55) / 0.45) };
        for x in 0..w {
            let u = f64::from(x) / wf.max(1.0);
            // Two aurora ribbons sweeping across, each a soft band around a sine curve.
            let curve = 0.30 + 0.16 * (u * 3.1 + 0.6).sin() + 0.05 * (u * 7.0).sin();
            let d1 = (v - curve) / 0.085;
            let a1 = (-d1 * d1).exp() * 0.55;
            let curve2 = 0.62 + 0.13 * (u * 2.3 + 2.4).sin();
            let d2 = (v - curve2) / 0.11;
            let a2 = (-d2 * d2).exp() * 0.38;
            // A soft glow upper-left of center, and a gentle vignette.
            let (gx, gy) = (u - 0.38, v - 0.34);
            let glow = (-(gx * gx + gy * gy) / 0.09).exp() * 0.30;
            let vig = 1.0 - 0.28 * ((u - 0.5).powi(2) + (v - 0.5).powi(2));
            let mut c = mix_rgb(base, ribbon, a1.clamp(0.0, 1.0));
            c = mix_rgb(c, ribbon2, a2.clamp(0.0, 1.0));
            c = mix_rgb(c, (220.0, 245.0, 255.0), glow.clamp(0.0, 1.0));
            fb.set(x, y, px((c.0 * vig, c.1 * vig, c.2 * vig)));
        }
    }
    fb
}

/// The Vista/7 desktop's ground over its whole area (`w` x `h` screen pixels holding
/// `screens`, the main one first): the era's aurora over each screen, or the person's
/// own picture when they chose one (`choice`, `read` once read; Stretch fills the
/// screen keeping its shape, as Vista/7's Fill did, Center and Tile as named). While
/// their picture is not read yet the aurora shows.
pub fn ground(w: i32, h: i32, screens: &[Rect], style: BarStyle, choice: &crate::display::Choice, read: Option<&Picture>) -> Framebuffer {
    let mut fb = Framebuffer::new(w.max(0), h.max(0), DESKTOP);
    let whole = [Rect::new(0, 0, w.max(0), h.max(0))];
    let screens = if screens.is_empty() { &whole[..] } else { screens };
    // The person's own picture, or the era pack's wallpaper (the platform hands it
    // as `read` with this choice's wallpaper named ERA_PACK_WALLPAPER).
    let own = (choice.own().is_some() || choice.wallpaper.as_deref() == Some(ERA_PACK_WALLPAPER))
        .then_some(read)
        .flatten()
        .filter(|p| p.width > 0 && p.height > 0);
    for s in screens {
        match (own, choice.show) {
            (Some(p), crate::display::Show::Stretch) => fb.blit(&crate::xp_desktop::fill(p, s.w, s.h), s.x, s.y),
            (Some(p), crate::display::Show::Center) => {
                let part = Framebuffer { width: p.width, height: p.height, pixels: p.pixels.clone() };
                fb.blit(&part, s.x + (s.w - p.width) / 2, s.y + (s.h - p.height) / 2);
            }
            (Some(p), crate::display::Show::Tile) => {
                let part = Framebuffer { width: p.width, height: p.height, pixels: p.pixels.clone() };
                let mut y = s.y;
                while y < s.bottom() {
                    let mut x = s.x;
                    while x < s.right() {
                        fb.blit(&part, x, y);
                        x += p.width.max(1);
                    }
                    y += p.height.max(1);
                }
            }
            _ => fb.blit(&wallpaper(style, s.w, s.h), s.x, s.y),
        }
    }
    fb
}

// ---- The own icons, drawn by code ----

/// A supersampled canvas in unit coordinates (the icon is 1x1), drawn with shapes and
/// averaged down to the size shown, so every size is smooth.
struct Canvas {
    n: i32,
    ss: i32,
    pixels: Vec<u32>,
}

impl Canvas {
    fn new(n: i32) -> Canvas {
        let ss = 4;
        Canvas { n: n.max(1), ss, pixels: vec![0; (n.max(1) * ss * n.max(1) * ss) as usize] }
    }

    fn side(&self) -> i32 {
        self.n * self.ss
    }

    /// Fills where `inside` (unit coordinates) holds, with `color` (straight alpha),
    /// laid over what is there.
    fn fill(&mut self, inside: impl Fn(f64, f64) -> bool, color: impl Fn(f64, f64) -> u32) {
        let side = self.side();
        for y in 0..side {
            for x in 0..side {
                let (u, v) = ((f64::from(x) + 0.5) / f64::from(side), (f64::from(y) + 0.5) / f64::from(side));
                if inside(u, v) {
                    let at = (y * side + x) as usize;
                    self.pixels[at] = over(self.pixels[at], color(u, v));
                }
            }
        }
    }

    fn finish(self) -> Icon {
        let (n, ss) = (self.n, self.ss);
        let side = n * ss;
        let mut pixels = vec![0u32; (n * n) as usize];
        for y in 0..n {
            for x in 0..n {
                let (mut a, mut r, mut g, mut b) = (0u64, 0u64, 0u64, 0u64);
                for dy in 0..ss {
                    for dx in 0..ss {
                        let p = self.pixels[((y * ss + dy) * side + x * ss + dx) as usize];
                        let pa = u64::from(p >> 24);
                        a += pa;
                        r += u64::from((p >> 16) & 0xFF) * pa;
                        g += u64::from((p >> 8) & 0xFF) * pa;
                        b += u64::from(p & 0xFF) * pa;
                    }
                }
                let cells = (ss * ss) as u64;
                pixels[(y * n + x) as usize] = if a == 0 {
                    0
                } else {
                    (((a / cells) as u32) << 24) | (((r / a) as u32) << 16) | (((g / a) as u32) << 8) | (b / a) as u32
                };
            }
        }
        Icon { width: n, height: n, pixels }
    }
}

/// `src` (straight alpha) over `dst`.
fn over(dst: u32, src: u32) -> u32 {
    let sa = src >> 24;
    if sa == 0 {
        return dst;
    }
    if sa == 255 {
        return src;
    }
    let da = dst >> 24;
    let oa = sa * 255 + da * (255 - sa);
    if oa == 0 {
        return 0;
    }
    let ch = |k: u32| {
        let (sc, dc) = ((src >> k) & 0xFF, (dst >> k) & 0xFF);
        ((sc * sa * 255 + dc * da * (255 - sa) + oa / 2) / oa).min(255) << k
    };
    ((oa + 127) / 255) << 24 | ch(16) | ch(8) | ch(0)
}

fn solid(c: Rgb) -> impl Fn(f64, f64) -> u32 {
    move |_, _| px(c)
}

fn alpha(c: Rgb, a: u32) -> impl Fn(f64, f64) -> u32 {
    move |_, _| (a << 24) | (px(c) & 0xFF_FFFF)
}

/// A vertical gradient between `y0` and `y1` (unit coordinates).
fn grad(y0: f64, y1: f64, top: Rgb, bottom: Rgb) -> impl Fn(f64, f64) -> u32 {
    move |_, v| px(mix_rgb(top, bottom, ((v - y0) / (y1 - y0).max(0.001)).clamp(0.0, 1.0)))
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> impl Fn(f64, f64) -> bool {
    move |u, v| u >= x0 && u < x1 && v >= y0 && v < y1
}

fn rrect(x0: f64, y0: f64, x1: f64, y1: f64, r: f64) -> impl Fn(f64, f64) -> bool {
    move |u, v| {
        if !(u >= x0 && u < x1 && v >= y0 && v < y1) {
            return false;
        }
        let cx = u.clamp(x0 + r, x1 - r);
        let cy = v.clamp(y0 + r, y1 - r);
        (u - cx).powi(2) + (v - cy).powi(2) <= r * r
    }
}

fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> impl Fn(f64, f64) -> bool {
    move |u, v| ((u - cx) / rx).powi(2) + ((v - cy) / ry).powi(2) <= 1.0
}

fn ring(cx: f64, cy: f64, rx: f64, ry: f64, thick: f64) -> impl Fn(f64, f64) -> bool {
    move |u, v| {
        let d = ((u - cx) / rx).powi(2) + ((v - cy) / ry).powi(2);
        d <= 1.0 && d >= (1.0 - thick).powi(2)
    }
}

fn poly(points: &[(f64, f64)]) -> impl Fn(f64, f64) -> bool + '_ {
    move |u, v| {
        let mut inside = false;
        let mut j = points.len() - 1;
        for i in 0..points.len() {
            let (xi, yi) = points[i];
            let (xj, yj) = points[j];
            if (yi > v) != (yj > v) && u < (xj - xi) * (v - yi) / (yj - yi) + xi {
                inside = !inside;
            }
            j = i;
        }
        inside
    }
}

/// A line segment of width `w` (unit coordinates).
fn line(x0: f64, y0: f64, x1: f64, y1: f64, w: f64) -> impl Fn(f64, f64) -> bool {
    move |u, v| {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let t = (((u - x0) * dx + (v - y0) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
        let (px_, py_) = (x0 + t * dx, y0 + t * dy);
        (u - px_).powi(2) + (v - py_).powi(2) <= (w / 2.0).powi(2)
    }
}

fn folder(c: &mut Canvas) {
    // Back panel with its tab, then the front panel a shade lighter, Vista/7's yellow.
    c.fill(poly(&[(0.06, 0.30), (0.06, 0.86), (0.94, 0.86), (0.94, 0.30), (0.46, 0.30), (0.38, 0.20), (0.06, 0.20)]), grad(0.20, 0.86, (250.0, 214.0, 110.0), (232.0, 176.0, 64.0)));
    c.fill(poly(&[(0.06, 0.38), (0.94, 0.38), (0.90, 0.86), (0.10, 0.86)]), grad(0.38, 0.86, (255.0, 228.0, 140.0), (240.0, 190.0, 80.0)));
    c.fill(rect(0.06, 0.38, 0.94, 0.42), alpha((255.0, 255.0, 255.0), 90));
}

fn computer(c: &mut Canvas) {
    // The tower at the right, the monitor in front of it.
    c.fill(rrect(0.66, 0.24, 0.94, 0.86, 0.04), grad(0.24, 0.86, (120.0, 132.0, 148.0), (70.0, 82.0, 100.0)));
    c.fill(rect(0.72, 0.34, 0.88, 0.40), solid((40.0, 48.0, 60.0)));
    c.fill(ellipse(0.80, 0.74, 0.035, 0.035), solid((90.0, 220.0, 140.0)));
    c.fill(rrect(0.04, 0.14, 0.76, 0.72, 0.05), grad(0.14, 0.72, (52.0, 60.0, 74.0), (24.0, 30.0, 42.0)));
    c.fill(rect(0.09, 0.19, 0.71, 0.64), grad(0.19, 0.64, (90.0, 170.0, 235.0), (24.0, 92.0, 170.0)));
    // The screen's aurora sweep and gloss.
    c.fill(poly(&[(0.09, 0.52), (0.40, 0.30), (0.71, 0.42), (0.71, 0.64), (0.09, 0.64)]), alpha((150.0, 225.0, 245.0), 110));
    c.fill(poly(&[(0.09, 0.19), (0.38, 0.19), (0.20, 0.64), (0.09, 0.64)]), alpha((255.0, 255.0, 255.0), 46));
    c.fill(rect(0.34, 0.72, 0.46, 0.80), solid((40.0, 48.0, 60.0)));
    c.fill(rrect(0.24, 0.80, 0.56, 0.86, 0.02), grad(0.80, 0.86, (90.0, 102.0, 120.0), (52.0, 62.0, 78.0)));
}

fn user_files(c: &mut Canvas) {
    folder(c);
    // The person's badge over the folder's front.
    c.fill(ellipse(0.50, 0.60, 0.21, 0.21), grad(0.39, 0.81, (170.0, 220.0, 250.0), (90.0, 160.0, 220.0)));
    c.fill(ellipse(0.50, 0.53, 0.085, 0.085), solid((245.0, 248.0, 252.0)));
    c.fill(ellipse(0.50, 0.76, 0.14, 0.10), solid((245.0, 248.0, 252.0)));
    c.fill(ring(0.50, 0.60, 0.21, 0.21, 0.10), alpha((255.0, 255.0, 255.0), 150));
}

fn network(c: &mut Canvas) {
    // The globe, its meridians, and a small monitor at its foot.
    c.fill(ellipse(0.46, 0.44, 0.36, 0.36), grad(0.08, 0.80, (130.0, 210.0, 250.0), (30.0, 110.0, 200.0)));
    c.fill(ring(0.46, 0.44, 0.36, 0.36, 0.07), alpha((230.0, 248.0, 255.0), 200));
    c.fill(ring(0.46, 0.44, 0.17, 0.36, 0.10), alpha((230.0, 248.0, 255.0), 170));
    c.fill(rect(0.10, 0.425, 0.82, 0.455), alpha((230.0, 248.0, 255.0), 170));
    c.fill(ellipse(0.33, 0.30, 0.13, 0.09), alpha((255.0, 255.0, 255.0), 90));
    c.fill(rrect(0.52, 0.58, 0.96, 0.88, 0.04), grad(0.58, 0.88, (52.0, 60.0, 74.0), (24.0, 30.0, 42.0)));
    c.fill(rect(0.57, 0.63, 0.91, 0.82), grad(0.63, 0.82, (90.0, 170.0, 235.0), (24.0, 92.0, 170.0)));
}

fn control_panel(c: &mut Canvas) {
    c.fill(rrect(0.08, 0.14, 0.92, 0.88, 0.07), grad(0.14, 0.88, (240.0, 246.0, 252.0), (196.0, 214.0, 232.0)));
    c.fill(rrect(0.08, 0.14, 0.92, 0.30, 0.07), grad(0.14, 0.30, (70.0, 140.0, 210.0), (40.0, 104.0, 180.0)));
    // Three sliders, as the panel's gauges.
    for (row, at, color) in [(0.44, 0.62, (235.0, 120.0, 60.0)), (0.60, 0.36, (70.0, 180.0, 90.0)), (0.76, 0.52, (70.0, 130.0, 230.0))] {
        c.fill(rrect(0.18, row - 0.022, 0.82, row + 0.022, 0.022), solid((150.0, 168.0, 188.0)));
        c.fill(ellipse(at, row, 0.055, 0.055), grad(row - 0.055, row + 0.055, mix_rgb(color, (255.0, 255.0, 255.0), 0.35), color));
    }
}

fn recycle_bin(c: &mut Canvas, full: bool) {
    if full {
        // Crumpled paper above the rim.
        for (cx, cy, r) in [(0.36, 0.20, 0.13), (0.56, 0.15, 0.15), (0.72, 0.22, 0.11)] {
            c.fill(ellipse(cx, cy, r, r * 0.9), grad(cy - r, cy + r, (252.0, 252.0, 250.0), (205.0, 210.0, 216.0)));
        }
    }
    // The translucent bin: rim, tapered body, recycle arrows.
    c.fill(poly(&[(0.24, 0.30), (0.76, 0.30), (0.70, 0.90), (0.30, 0.90)]), alpha((190.0, 222.0, 240.0), 150));
    c.fill(poly(&[(0.24, 0.30), (0.44, 0.30), (0.40, 0.90), (0.30, 0.90)]), alpha((255.0, 255.0, 255.0), 70));
    c.fill(rrect(0.20, 0.24, 0.80, 0.33, 0.03), grad(0.24, 0.33, (220.0, 238.0, 250.0), (160.0, 200.0, 228.0)));
    let green = (52.0, 168.0, 84.0);
    for k in 0..3 {
        let a = f64::from(k) * 2.094 + 0.5;
        let (cx, cy) = (0.50 + 0.11 * a.cos(), 0.60 + 0.11 * a.sin());
        let tip = a + 1.15;
        let (tx, ty) = (0.50 + 0.15 * tip.cos(), 0.60 + 0.15 * tip.sin());
        c.fill(line(cx, cy, tx, ty, 0.055), solid(green));
        c.fill(poly(&[(tx, ty), (tx - 0.07 * (tip - 0.7).cos(), ty - 0.07 * (tip - 0.7).sin()), (tx - 0.07 * (tip + 0.7).cos(), ty - 0.07 * (tip + 0.7).sin())]), solid(green));
    }
}

fn internet_explorer(c: &mut Canvas) {
    // The blue e with its orbit swoosh, drawn as shapes (no letterform is copied).
    c.fill(ring(0.48, 0.52, 0.34, 0.34, 0.30), grad(0.18, 0.86, (90.0, 180.0, 245.0), (20.0, 100.0, 200.0)));
    c.fill(rect(0.16, 0.47, 0.80, 0.57), grad(0.47, 0.57, (90.0, 180.0, 245.0), (30.0, 120.0, 215.0)));
    // The opening at the right, and the gold orbit across.
    c.fill(rect(0.62, 0.60, 0.86, 0.78), alpha((0.0, 0.0, 0.0), 0));
    c.fill(ring(0.50, 0.50, 0.48, 0.20, 0.16), grad(0.30, 0.70, (250.0, 205.0, 80.0), (225.0, 160.0, 40.0)));
}

fn unknown_file(c: &mut Canvas) {
    c.fill(poly(&[(0.26, 0.08), (0.62, 0.08), (0.78, 0.26), (0.78, 0.92), (0.26, 0.92)]), grad(0.08, 0.92, (255.0, 255.0, 255.0), (222.0, 232.0, 242.0)));
    c.fill(poly(&[(0.62, 0.08), (0.62, 0.26), (0.78, 0.26)]), solid((180.0, 198.0, 218.0)));
}

fn shortcut_arrow(c: &mut Canvas) {
    // Vista/7's shortcut overlay: a pale rounded square with a curved arrow.
    c.fill(rrect(0.02, 0.58, 0.44, 0.98, 0.08), alpha((245.0, 250.0, 255.0), 225));
    c.fill(rrect(0.02, 0.58, 0.44, 0.98, 0.08), alpha((120.0, 150.0, 180.0), 60));
    let ink = (40.0, 90.0, 150.0);
    c.fill(line(0.13, 0.88, 0.30, 0.70, 0.07), solid(ink));
    c.fill(poly(&[(0.36, 0.64), (0.36, 0.82), (0.20, 0.66)]), solid(ink));
}

/// What a drawn picture stands for, for the cache.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Drawn {
    System(System, bool),
    Folder,
    Unknown,
    Arrow,
}

fn drawn(what: Drawn, n: i32) -> Icon {
    thread_local! {
        static CACHE: std::cell::RefCell<std::collections::HashMap<(Drawn, i32), Icon>> =
            std::cell::RefCell::new(std::collections::HashMap::new());
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 64 {
            cache.clear();
        }
        cache
            .entry((what, n))
            .or_insert_with(|| {
                let mut c = Canvas::new(n);
                match what {
                    Drawn::System(System::Computer | System::MyComputer, _) => computer(&mut c),
                    Drawn::System(System::UserFiles | System::MyDocuments, _) => user_files(&mut c),
                    Drawn::System(System::Network | System::MyNetworkPlaces, _) => network(&mut c),
                    Drawn::System(System::ControlPanel, _) => control_panel(&mut c),
                    Drawn::System(System::RecycleBin, full) => recycle_bin(&mut c, full),
                    Drawn::System(System::InternetExplorer, _) => internet_explorer(&mut c),
                    Drawn::System(_, _) => unknown_file(&mut c),
                    Drawn::Folder => folder(&mut c),
                    Drawn::Unknown => unknown_file(&mut c),
                    Drawn::Arrow => shortcut_arrow(&mut c),
                }
                c.finish()
            })
            .clone()
    })
}

/// A live picture asked of Windows at a size (`xp_desktop::LivePictures`' shape).
pub type LivePictures<'a> = &'a dyn Fn(&str, i32) -> Option<Icon>;

/// Whether icon `i` is one of the person's own items whose picture Windows can give at
/// the size shown.
pub fn is_live(d: &Desktop, i: usize) -> bool {
    matches!(d.items.get(i).map(|it| &it.picture), Some(Shown::Own(Some(_)) | Shown::Shell(_)))
}

/// The pictures the Vista/7 desktop wants read at the size shown: each live item's file
/// at `scale` times the icon size.
pub fn live_wants(d: &Desktop, scale: Scale) -> Vec<(String, i32)> {
    if !d.show_icons() {
        return Vec::new();
    }
    let n = scale.len(d.icon_px());
    (0..d.items.len()).filter(|&i| is_live(d, i)).map(|i| (d.items[i].id.clone(), n)).collect()
}

/// Icon `i`'s picture at its final size (`scale` times the icon size): the own icons
/// and folders drawn by code at that size, the person's items with Windows' picture at
/// that size once read (`live`), else their 32x32 enlarged smoothly; a shortcut its
/// arrow over it.
pub fn final_picture(d: &Desktop, i: usize, scale: Scale, live: LivePictures) -> Option<Icon> {
    let item = d.items.get(i)?;
    let n = scale.len(d.icon_px()).max(1);
    // The era pack's own picture first (Athrio, 2026-12-21): Computer,
    // Recycle Bin, Network, Control Panel and folders from the
    // person's Vista/7 ISO where the pack holds them, at the size
    // shown; the code-drawn picture is the no-pack mode.
    let pack_era = match d.later_style() {
        Some(BarStyle::Vista) => Some(crate::era_assets::PackEra::Vista),
        Some(BarStyle::Seven) => Some(crate::era_assets::PackEra::Seven),
        _ => None,
    };
    let pack_name = match &item.picture {
        Shown::System(System::Computer | System::MyComputer) => Some("icons/my-computer"),
        Shown::System(System::RecycleBin) => Some(if d.recycle_full {
            "icons/recycle-bin-full"
        } else {
            "icons/recycle-bin-empty"
        }),
        Shown::System(System::Network | System::MyNetworkPlaces) => Some("icons/network"),
        Shown::System(System::ControlPanel) => Some("icons/control-panel"),
        Shown::Folder => Some("icons/folder"),
        _ => None,
    };
    if let (Some(era), Some(name)) = (pack_era, pack_name)
        && let Some(icon) = crate::era_icons::desktop_pack_icon(era, name, n)
    {
        let mut icon = icon;
        if item.shortcut {
            let arrow = drawn(Drawn::Arrow, n);
            for (p, a) in icon.pixels.iter_mut().zip(&arrow.pixels) {
                *p = over(*p, *a);
            }
        }
        return Some(icon);
    }
    let mut icon = match &item.picture {
        Shown::System(s) => drawn(Drawn::System(*s, d.recycle_full), n),
        Shown::Folder => drawn(Drawn::Folder, n),
        Shown::Art(_) => drawn(Drawn::Unknown, n),
        Shown::Kind(_) => drawn(Drawn::Unknown, n),
        Shown::Own(_) | Shown::Shell(_) => {
            if let Some(big) = live(&item.id, n).filter(|b| b.width == n && b.height == n) {
                big
            } else {
                let base = match &item.picture {
                    Shown::Own(icon) => icon.clone(),
                    Shown::Shell(p) => p.large.clone(),
                    _ => None,
                };
                match base {
                    Some(icon) => crate::xp4::resample(&icon, n, n),
                    None => drawn(Drawn::Unknown, n),
                }
            }
        }
    };
    if item.shortcut {
        let arrow = drawn(Drawn::Arrow, n);
        for (p, a) in icon.pixels.iter_mut().zip(&arrow.pixels) {
            *p = over(*p, *a);
        }
    }
    Some(icon)
}

// ---- Painting ----

fn premultiply(c: u32) -> u32 {
    let a = c >> 24;
    let m = |k: u32| ((((c >> k) & 0xFF) * a + 127) / 255) << k;
    a << 24 | m(16) | m(8) | m(0)
}

/// Lays `icon` (straight alpha) with its corner at (x, y) of `out`, inside `clip`;
/// `opacity` of 255 is the picture as it is.
fn lay(out: &mut Framebuffer, icon: &Icon, x: i32, y: i32, clip: Rect, opacity: u32) {
    let (x0, y0) = (x.max(clip.x).max(0), y.max(clip.y).max(0));
    let (x1, y1) = ((x + icon.width).min(clip.right()).min(out.width), (y + icon.height).min(clip.bottom()).min(out.height));
    for fy in y0..y1 {
        for fx in x0..x1 {
            let p = icon.pixels[((fy - y) * icon.width + fx - x) as usize];
            let a = (p >> 24) * opacity / 255;
            if a == 0 {
                continue;
            }
            let at = (fy * out.width + fx) as usize;
            let bg = out.pixels[at];
            let ch = |k: u32| (((p >> k) & 0xFF) * a + ((bg >> k) & 0xFF) * (255 - a) + 127) / 255;
            out.pixels[at] = 0xFF00_0000 | ch(16) << 16 | ch(8) << 8 | ch(0);
        }
    }
}

/// A translucent rounded rectangle (the selection, the band) over `out`, inside `clip`.
fn glass_rect(out: &mut Framebuffer, r: Rect, clip: Rect, fill: u32, border: u32) {
    let radius = 4;
    let inside = |x: i32, y: i32, r: Rect| {
        if x < r.x || x >= r.right() || y < r.y || y >= r.bottom() {
            return false;
        }
        let cx = x.clamp(r.x + radius, r.right() - 1 - radius);
        let cy = y.clamp(r.y + radius, r.bottom() - 1 - radius);
        (x - cx).pow(2) + (y - cy).pow(2) <= radius * radius
    };
    let (x0, y0) = (r.x.max(clip.x).max(0), r.y.max(clip.y).max(0));
    let (x1, y1) = (r.right().min(clip.right()).min(out.width), r.bottom().min(clip.bottom()).min(out.height));
    for y in y0..y1 {
        for x in x0..x1 {
            if !inside(x, y, r) {
                continue;
            }
            let edge = !inside(x - 1, y, r) || !inside(x + 1, y, r) || !inside(x, y - 1, r) || !inside(x, y + 1, r);
            let p = if edge { border } else { fill };
            let a = p >> 24;
            if a == 0 {
                continue;
            }
            let at = (y * out.width + x) as usize;
            let bg = out.pixels[at];
            let ch = |k: u32| (((p >> k) & 0xFF) * a + ((bg >> k) & 0xFF) * (255 - a) + 127) / 255;
            out.pixels[at] = 0xFF00_0000 | ch(16) << 16 | ch(8) << 8 | ch(0);
        }
    }
}

/// Draws icon `i`'s label into the 1x `layer` (its corner at `origin`): the soft dark
/// shadow Vista/7 put under the white letters, then the letters. The mask is the
/// letters' coverage (Segoe's smooth edges keep theirs).
fn label_into(layer: &mut Framebuffer, origin: (i32, i32), font: &Font, lines: &[String], boxr: Rect, line_h: i32) {
    let (bw, bh) = (boxr.w, boxr.h);
    if bw <= 0 || bh <= 0 {
        return;
    }
    let mut mask = Framebuffer::new(bw, bh, 0xFF00_0000);
    for (n, line) in lines.iter().enumerate() {
        let x = 2 + (bw - 4 - font.measure(line)) / 2;
        font.draw(&mut mask, x, 1 + n as i32 * line_h, line, 0xFFFF_FFFF);
    }
    let cover = |x: i32, y: i32| -> u32 {
        if x < 0 || y < 0 || x >= bw || y >= bh {
            0
        } else {
            let p = mask.get(x, y);
            ((p >> 16) & 0xFF).max((p >> 8) & 0xFF).max(p & 0xFF)
        }
    };
    // The shadow: the coverage blurred and laid dark, a pixel down and right.
    for y in -2..bh + 3 {
        for x in -2..bw + 3 {
            let mut sum = 0u32;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    sum += cover(x - 1 + dx, y - 2 + dy);
                }
            }
            let a = (sum / 9 * 3 / 5).min(255);
            let (lx, ly) = (boxr.x + x - origin.0, boxr.y + y - origin.1);
            if a > 0 && lx >= 0 && ly >= 0 && lx < layer.width && ly < layer.height && layer.get(lx, ly) >> 24 < a {
                layer.set(lx, ly, a << 24);
            }
        }
    }
    for y in 0..bh {
        for x in 0..bw {
            let a = cover(x, y);
            if a > 0 {
                let (lx, ly) = (boxr.x + x - origin.0, boxr.y + y - origin.1);
                if lx >= 0 && ly >= 0 && lx < layer.width && ly < layer.height {
                    layer.set(lx, ly, (a << 24) | 0xFF_FFFF);
                }
            }
        }
    }
}

/// Lays the 1x `layer` (straight alpha; its corner at `origin`, a multiple of 4) over
/// `out` at `scale`, inside `clip`, at `opacity` (as `xp_desktop` lays its labels).
fn lay_layer(out: &mut Framebuffer, layer: &Framebuffer, origin: (i32, i32), scale: Scale, clip: Rect, opacity: u32) {
    let (ox, oy) = (scale.at(origin.0), scale.at(origin.1));
    let pre = Framebuffer { width: layer.width, height: layer.height, pixels: layer.pixels.iter().map(|&c| premultiply(c)).collect() };
    let way = if scale.way == Way::EvenLight { Way::Even } else { scale.way };
    let big = scale.with_way(way).enlarge_part(&pre, Rect::new(0, 0, scale.len(layer.width), scale.len(layer.height)));
    let (x0, y0) = (ox.max(clip.x).max(0), oy.max(clip.y).max(0));
    let (x1, y1) = ((ox + big.width).min(clip.right()).min(out.width), (oy + big.height).min(clip.bottom()).min(out.height));
    for fy in y0..y1 {
        for fx in x0..x1 {
            let p = big.pixels[((fy - oy) * big.width + fx - ox) as usize];
            let a = (p >> 24) * opacity / 255;
            if a == 0 {
                continue;
            }
            let at = (fy * out.width + fx) as usize;
            let bg = out.pixels[at];
            let ch = |k: u32| (((p >> k) & 0xFF) * opacity / 255 + (((bg >> k) & 0xFF) * (255 - a) + 127) / 255).min(255);
            out.pixels[at] = 0xFF00_0000 | ch(16) << 16 | ch(8) << 8 | ch(0);
        }
    }
}

fn intersects(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// Paints the part `region` (desktop pixels at 1x) of the Vista/7 desktop `d` into
/// `out`, which holds the whole desktop at the screen's own pixels, from `ground`:
/// the wallpaper, the translucent selection, every icon that reaches into it with its
/// shadowed label, the selection band, the dragged icons and the rename box. Returns
/// the screen pixels painted.
#[allow(clippy::too_many_arguments)]
pub fn paint_with(
    out: &mut Framebuffer,
    ground: &Framebuffer,
    d: &Desktop,
    theme: &Theme,
    font: &Font,
    scale: Scale,
    region: Rect,
    live: LivePictures,
) -> Rect {
    let x0 = (region.x - 3).div_euclid(4) * 4;
    let y0 = (region.y - 4).div_euclid(4) * 4;
    let x1 = (region.right() + 6).div_euclid(4) * 4;
    let y1 = (region.bottom() + 7).div_euclid(4) * 4;
    let r = Rect::new(x0, y0, x1 - x0, y1 - y0);
    let clip = {
        let s = scale.rect(r);
        let (a, b) = (s.x.max(0), s.y.max(0));
        Rect::new(a, b, s.right().min(out.width) - a, s.bottom().min(out.height) - b)
    };
    if clip.w <= 0 || clip.h <= 0 {
        return Rect::new(0, 0, 0, 0);
    }
    for y in clip.y..clip.bottom() {
        let at = (y * out.width + clip.x) as usize;
        if y < ground.height && clip.right() <= ground.width {
            let from = (y * ground.width + clip.x) as usize;
            out.pixels[at..at + clip.w as usize].copy_from_slice(&ground.pixels[from..from + clip.w as usize]);
        } else {
            out.pixels[at..at + clip.w as usize].fill(DESKTOP);
        }
    }
    if !d.show_icons() {
        return clip;
    }
    let renaming = d.renaming();
    // The selection first, under the pictures: Vista/7's translucent rounded box
    // around picture and label together.
    for i in d.paint_order() {
        if !intersects(d.bounds(font, i), r) || renaming == Some(i) {
            continue;
        }
        if d.shows_selected(i, d.active) {
            let b = d.bounds(font, i);
            let sel = scale.rect(Rect::new(b.x - 3, b.y - 3, b.w + 6, b.h + 6));
            glass_rect(out, sel, clip, 0x4678_B4F0, 0xA0A0_D2FF);
        }
    }
    let mut layer = Framebuffer::new(r.w, r.h, 0);
    for i in d.paint_order() {
        if !intersects(d.bounds(font, i), r) {
            continue;
        }
        let pic = d.icon_rect(i);
        if let Some(icon) = final_picture(d, i, scale, live) {
            let opacity = if d.is_faded(i) { 128 } else { 255 };
            lay(out, &icon, scale.at(pic.x), scale.at(pic.y), clip, opacity);
        }
        if renaming == Some(i) {
            continue;
        }
        let (lines, boxr) = d.label(font, i);
        label_into(&mut layer, (r.x, r.y), font, &lines, boxr, d.line_h());
    }
    d.paint_rename(&mut layer, theme, font, r);
    lay_layer(out, &layer, (r.x, r.y), scale, clip, 255);
    if let Some((delta, items)) = d.drag_now() {
        let mut dragged = Framebuffer::new(r.w, r.h, 0);
        for &i in items.iter().filter(|&&i| i < d.items.len()) {
            let pic = d.icon_rect(i);
            if let Some(icon) = final_picture(d, i, scale, live) {
                lay(out, &icon, scale.at(pic.x + delta.0), scale.at(pic.y + delta.1), clip, 170);
            }
            let (lines, boxr) = d.label(font, i);
            let moved = Rect::new(boxr.x + delta.0, boxr.y + delta.1, boxr.w, boxr.h);
            label_into(&mut dragged, (r.x, r.y), font, &lines, moved, d.line_h());
        }
        lay_layer(out, &dragged, (r.x, r.y), scale, clip, 170);
    }
    if let Some(band) = d.band_now() {
        glass_rect(out, scale.rect(band), clip, 0x3850_96DC, 0xB478_B4F0);
    }
    clip
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop_icons::Item;

    fn segoe() -> &'static Font {
        crate::text::segoe(12, false)
    }

    #[test]
    fn the_wallpaper_is_ours_and_differs_by_era() {
        let vista = wallpaper(BarStyle::Vista, 320, 200);
        let seven = wallpaper(BarStyle::Seven, 320, 200);
        assert_eq!((vista.width, vista.height), (320, 200));
        assert_ne!(vista.pixels, seven.pixels, "Vista darker, 7 brighter");
        let mean = |fb: &Framebuffer| fb.pixels.iter().map(|p| u64::from((p >> 8) & 0xFF)).sum::<u64>() / fb.pixels.len() as u64;
        assert!(mean(&seven) > mean(&vista), "7's aurora is the brighter");
        assert!(vista.pixels.iter().all(|p| p >> 24 == 0xFF), "opaque");
        // Deterministic: the same screen paints the same picture.
        assert_eq!(wallpaper(BarStyle::Seven, 64, 48).pixels, wallpaper(BarStyle::Seven, 64, 48).pixels);
    }

    #[test]
    fn the_ground_uses_the_persons_picture_when_chosen() {
        let pic = Picture { width: 4, height: 4, pixels: vec![0xFF20_4060; 16] };
        let choice = crate::display::Choice { wallpaper: Some("C:\\mine.png".into()), show: crate::display::Show::Stretch, pattern: None };
        let fb = ground(40, 30, &[], BarStyle::Seven, &choice, Some(&pic));
        assert!(fb.pixels.iter().all(|&p| p == 0xFF20_4060), "their picture fills the screen");
        // Not read yet: the era's aurora, never a blank desktop.
        let fb = ground(40, 30, &[], BarStyle::Seven, &choice, None);
        assert_eq!(fb.pixels, wallpaper(BarStyle::Seven, 40, 30).pixels);
        let plain = crate::display::Choice::plain();
        assert_eq!(ground(40, 30, &[], BarStyle::Vista, &plain, None).pixels, wallpaper(BarStyle::Vista, 40, 30).pixels);
    }

    #[test]
    fn the_own_icons_are_drawn_at_every_size() {
        for system in [System::Computer, System::UserFiles, System::Network, System::ControlPanel, System::RecycleBin, System::InternetExplorer] {
            for n in [32, 48, 96] {
                let icon = drawn(Drawn::System(system, false), n);
                assert_eq!((icon.width, icon.height), (n, n), "{system:?} {n}");
                assert!(icon.pixels.iter().any(|p| p >> 24 > 200), "{system:?} {n} has solid pixels");
                assert!(icon.pixels.iter().any(|p| p >> 24 == 0), "{system:?} {n} has see-through pixels");
            }
        }
        let empty = drawn(Drawn::System(System::RecycleBin, false), 48);
        let full = drawn(Drawn::System(System::RecycleBin, true), 48);
        assert_ne!(empty.pixels, full.pixels, "the full bin shows its paper");
    }

    #[test]
    fn painting_shows_selection_labels_and_hidden_icons() {
        let font = segoe();
        let mut d = Desktop::new_later(BarStyle::Seven, Rect::new(0, 0, 800, 560), "Athrio");
        d.put_back(&[System::Computer, System::UserFiles]);
        d.set_files(vec![Item {
            id: "C:\\Desk\\notes.txt".into(),
            name: "notes".into(),
            picture: Shown::Own(Some(Icon { width: 32, height: 32, pixels: vec![0xFF30_90D0; 32 * 32] })),
            shortcut: true,
            folder: false,
            type_name: String::new(),
            size: 1,
            modified: 0,
        }]);
        d.active = true;
        d.select_only(Some(0));
        let ground = ground(800, 560, &[], BarStyle::Seven, &crate::display::Choice::plain(), None);
        let mut out = ground.clone();
        let painted = paint_with(&mut out, &ground, &d, &crate::theme::WIN7, font, Scale::ONE, Rect::new(0, 0, 800, 560), &|_, _| None);
        assert_eq!(painted, Rect::new(0, 0, 800, 560));
        assert_ne!(out.pixels, ground.pixels, "icons and labels painted");
        // The live picture is wanted at the shown size for the person's item only.
        assert_eq!(live_wants(&d, Scale::ONE), vec![("C:\\Desk\\notes.txt".to_string(), 48)]);
        // Hidden icons: the ground alone, nothing wanted.
        d.set_show_icons(false);
        let mut out = ground.clone();
        paint_with(&mut out, &ground, &d, &crate::theme::WIN7, font, Scale::ONE, Rect::new(0, 0, 800, 560), &|_, _| None);
        assert_eq!(out.pixels, ground.pixels);
        assert!(live_wants(&d, Scale::ONE).is_empty());
    }
}
