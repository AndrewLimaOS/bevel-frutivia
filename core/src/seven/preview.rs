//! Windows 7's previews of a task button's windows (Aero only; the theme's TaskbandExtendedUI):
//! over the glass, a frame (1032) with its shadow (1033) around a row of entries, one a window,
//! each its title, its small picture and a live picture of the window (DWM's thumbnail, which the
//! platform lays over the place `Layout` gives) in a border (1035); the entry of the window in front
//! lit (1034 state 0), the one under the pointer lit more (state 3) and pressed (state 2), and on
//! it a close button (966 and its cross). Measured on the Windows 7 VM (Windows 7 Ultimate SP1,
//! Aero) at 100, 125, 150, 175 and 200% (2026-12-09); the platform shows it (`preview.rs`).
//!
//! PROVISIONAL: past 200% every measured length goes on by its last step; pictures of different
//! heights in one row centred on the tallest; a row too wide for the screen is not shown (Windows 7
//! shrank its pictures, then showed a list); the title's right end while the close button shows
//! (5 before it, within the 5 pixels the captures leave open).

use super::Dpi;
use crate::art::Look;
use crate::fb::{Framebuffer, Icon, Rect};

#[derive(Clone, Copy)]
struct Pic {
    w: i32,
    h: i32,
    bytes: crate::art::Pic,
}

impl Pic {
    fn px(&self, x: i32, y: i32) -> u32 {
        let i = ((y * self.w + x) * 4) as usize;
        let b = self.bytes.bytes();
        u32::from_be_bytes([b[i + 3], b[i], b[i + 1], b[i + 2]])
    }
}

const FRAME: Pic = Pic { w: 13, h: 169, bytes: crate::art::pic_exactly::<{ 13 * 169 * 4 }>("seven/preview-frame-1032-pm", Look::Win7) };
const SHADOW: Pic = Pic { w: 56, h: 65, bytes: crate::art::pic_exactly::<{ 56 * 65 * 4 }>("seven/preview-shadow-1033-pm", Look::Win7) };
const ENTRY: Pic = Pic { w: 7, h: 14, bytes: crate::art::pic_exactly::<{ 7 * 70 * 4 }>("seven/stack-list-hot-1034-pm", Look::Win7) };
const BORDER: Pic = Pic { w: 6, h: 6, bytes: crate::art::pic_exactly::<{ 6 * 6 * 4 }>("seven/preview-border-1035-pm", Look::Win7) };
const CLOSE: Pic = Pic { w: 13, h: 13, bytes: crate::art::pic_exactly::<{ 13 * 104 * 4 }>("seven/preview-close-966-pm", Look::Win7) };
const CROSSES: [Pic; 4] = [
    Pic { w: 8, h: 8, bytes: crate::art::pic_exactly::<{ 8 * 64 * 4 }>("seven/preview-close-glyph-96-pm", Look::Win7) },
    Pic { w: 10, h: 10, bytes: crate::art::pic_exactly::<{ 10 * 80 * 4 }>("seven/preview-close-glyph-120-pm", Look::Win7) },
    Pic { w: 12, h: 12, bytes: crate::art::pic_exactly::<{ 12 * 96 * 4 }>("seven/preview-close-glyph-144-pm", Look::Win7) },
    Pic { w: 16, h: 16, bytes: crate::art::pic_exactly::<{ 16 * 128 * 4 }>("seven/preview-close-glyph-192-pm", Look::Win7) },
];

/// The window around the frame for its shadow: left, right, top, bottom (1033's content margins;
/// the same at every scale).
pub const SHADOW_MARGINS: (i32, i32, i32, i32) = (13, 18, 12, 18);

/// The frame's bottom stands this many rows above the bar's top, at every scale.
pub const GAP: i32 = 8;

/// The title's colour.
pub const TITLE: u32 = 0xFFFF_FFFF;

/// The entries' states in 1034: the window in front, under the pointer, pressed.
const FRONT: i32 = 0;
const HOT: i32 = 3;
const PRESSED: i32 = 2;

/// Every measured length of the previews at a scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geo {
    pub dpi: Dpi,
    /// An entry's width, and the frame's margins around the entries: left and top, right and bottom.
    pub entry_w: i32,
    pub inset: i32,
    pub inset_end: i32,
    /// The largest window picture (a window is shrunk to fit it, never enlarged).
    pub max_w: i32,
    pub max_h: i32,
    /// From the frame's top to the picture's, and from the picture's bottom to the frame's.
    pub above: i32,
    pub below: i32,
    /// The small picture's side and its place in from the entry's left and top.
    pub icon: i32,
    pub icon_in: i32,
    /// The close button's side and its right edge in from the entry's.
    pub close: i32,
    pub close_in: i32,
    /// The title's letters (Segoe UI 9 pt).
    pub letters_px: i32,
}

/// A value measured at 100..200% (`table[q - 4]`), carried on past 200% by its last step.
const fn measured(q: i32, table: [i32; 5]) -> i32 {
    if q <= 8 { table[(q - 4) as usize] } else { table[4] + (table[4] - table[3]) * (q - 8) }
}

impl Geo {
    pub const fn of(dpi: Dpi) -> Geo {
        let q = dpi.quarters();
        Geo {
            dpi,
            entry_w: measured(q, [215, 269, 324, 378, 432]),
            inset: measured(q, [10, 12, 13, 15, 17]),
            inset_end: measured(q, [10, 12, 14, 16, 18]),
            max_w: measured(q, [200, 250, 299, 349, 400]),
            max_h: measured(q, [110, 137, 163, 190, 216]),
            above: measured(q, [39, 49, 58, 68, 77]),
            below: measured(q, [19, 23, 27, 31, 35]),
            icon: 4 * q,
            icon_in: measured(q, [8, 10, 13, 15, 17]),
            // 14 at 96 DPI scaled, halves up (the theme's 14 x 14); 2 a quarter from the right.
            close: (14 * q + 2) / 4,
            close_in: 2 * q,
            letters_px: 3 * q,
        }
    }

    /// A window's picture: its client area `w` x `h` shrunk to fit the largest, never enlarged.
    pub fn picture_size(&self, w: i32, h: i32) -> (i32, i32) {
        let (w, h) = (w.max(1), h.max(1));
        if w <= self.max_w && h <= self.max_h {
            (w, h)
        } else if i64::from(w) * i64::from(self.max_h) >= i64::from(h) * i64::from(self.max_w) {
            (self.max_w, ((2 * i64::from(h) * i64::from(self.max_w) + i64::from(w)) / (2 * i64::from(w))).max(1) as i32)
        } else {
            (((2 * i64::from(w) * i64::from(self.max_h) + i64::from(h)) / (2 * i64::from(h))).max(1) as i32, self.max_h)
        }
    }

    /// Where a window's picture starts in its entry: centred by its width before rounding (`w` x
    /// `h` shrunk to the tallest: 177.46 at 100% starts 18 in, not 19; the VM at every scale).
    pub fn picture_in(&self, w: i32, h: i32) -> i32 {
        let (w, h) = (i64::from(w.max(1)), i64::from(h.max(1)));
        let (ew, mw, mh) = (i64::from(self.entry_w), i64::from(self.max_w), i64::from(self.max_h));
        let (pw, ph) = self.picture_size(w as i32, h as i32);
        if (i64::from(pw), i64::from(ph)) == (w, h) || i64::from(pw) == mw {
            ((ew - i64::from(pw)).div_euclid(2)) as i32
        } else {
            ((ew * h - w * mh).div_euclid(2 * h)) as i32
        }
    }
}

/// One window's entry, in the window's own pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub entry: Rect,
    /// Where DWM's picture of the window goes (inside its border, 1 left and above, 2 right and below).
    pub picture: Rect,
    pub icon: Rect,
    pub close: Rect,
    /// The title's pen (the left of its cell) and its cell's top.
    pub title_x: i32,
    pub title_y: i32,
}

/// The previews of a button's windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub geo: Geo,
    /// The whole window (the frame and its shadow) on the screen.
    pub window: Rect,
    /// The frame in the window.
    pub frame: Rect,
    pub entries: Vec<Entry>,
}

/// Lays out the previews of windows whose client areas are `sizes` for the button at `button`
/// (screen pixels) on a bar whose top is `bar_top`, within `screen` (the monitor). None: the row
/// is wider than the screen.
pub fn layout(dpi: Dpi, sizes: &[(i32, i32)], button: Rect, bar_top: i32, screen: Rect) -> Option<Layout> {
    let g = Geo::of(dpi);
    let n = sizes.len() as i32;
    if n == 0 {
        return None;
    }
    let pictures: Vec<(i32, i32)> = sizes.iter().map(|&(w, h)| g.picture_size(w, h)).collect();
    let tallest = pictures.iter().map(|p| p.1).max().unwrap_or(1);
    let (fw, fh) = (g.inset + n * g.entry_w + (n - 1) * 2 + g.inset_end, g.above + tallest + g.below);
    let (sl, sr, st, sb) = SHADOW_MARGINS;
    let (ww, wh) = (fw + sl + sr, fh + st + sb);
    if ww > screen.w {
        return None;
    }
    // Centred on the button (the half pixel to the left), the whole window kept on the screen.
    let fx = button.x + (button.w - fw).div_euclid(2);
    let wx = (fx - sl).clamp(screen.x, screen.right() - ww);
    let fy = bar_top - GAP - fh;
    let window = Rect::new(wx, fy - st, ww, wh);
    let frame = Rect::new(sl, st, fw, fh);
    let entries = pictures
        .iter()
        .zip(sizes)
        .enumerate()
        .map(|(i, (&(pw, ph), &(w, h)))| {
            let entry = Rect::new(frame.x + g.inset + i as i32 * (g.entry_w + 2), frame.y + g.inset, g.entry_w, fh - g.inset - g.inset_end);
            let picture = Rect::new(entry.x + g.picture_in(w, h), frame.y + g.above + (tallest - ph) / 2, pw, ph);
            let icon = Rect::new(entry.x + g.icon_in, entry.y + g.icon_in, g.icon, g.icon);
            let close = Rect::new(entry.right() - g.close_in - g.close, icon.y + (g.icon - g.close) / 2, g.close, g.close);
            let font = crate::text::segoe(g.letters_px, false);
            Entry { entry, picture, icon, close, title_x: icon.right() + 5, title_y: icon.y + (g.icon - font.height) / 2 }
        })
        .collect();
    Some(Layout { geo: g, window, frame, entries })
}

/// One window as the previews show it.
#[derive(Clone, Copy, Debug)]
pub struct Shown<'a> {
    pub title: &'a str,
    pub icon: Option<&'a Icon>,
    /// The window is in front (its entry lit).
    pub front: bool,
}

/// The pointer on the previews.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointer {
    /// The entry under it (its close button shows).
    pub entry: Option<usize>,
    /// On the entry's close button.
    pub on_close: bool,
    /// The left button held (pressed where it went down, and still on it).
    pub down: bool,
}

/// Lays state `state` of `pic` as a nine-grid (margins left, right, top, bottom) over `r`.
fn nine(fb: &mut Framebuffer, pic: Pic, state: i32, r: Rect, m: (i32, i32, i32, i32)) {
    for y in 0..r.h {
        let sy = state * pic.h + super::menu::row_of(y, r.h, pic.h, m.2, m.3);
        for x in 0..r.w {
            fb.over_premultiplied(r.x + x, r.y + y, pic.px(super::menu::col_of(x, r.w, pic.w, m.0, m.1), sy));
        }
    }
}

/// Paints the previews into `fb` (the window's size, over whatever it holds: the platform paints
/// over black and over white for the see-through shares): the shadow, `glass` (the frame's size:
/// Aero's glass behind it, reflection laid) inside the frame, the frame, then each window's entry.
/// The pictures of the windows are DWM's, over the borders.
pub fn paint(fb: &mut Framebuffer, l: &Layout, glass: &Framebuffer, windows: &[Shown], pointer: Pointer) {
    let g = l.geo;
    let f = l.frame;
    for y in 0..glass.height.min(f.h) {
        // The glass's rounded corners: columns left out at each end of the frame's first and last
        // four rows (the VM's captures at every scale).
        let cut = match (y, f.h - 1 - y) {
            (0, _) => 4,
            (1, _) | (_, 0 | 1) => 2,
            (2 | 3, _) | (_, 2 | 3) => 1,
            _ => 0,
        };
        for x in cut..glass.width.min(f.w) - cut {
            fb.set(f.x + x, f.y + y, glass.get(x, y));
        }
    }
    nine(fb, SHADOW, 0, Rect::new(0, 0, l.window.w, l.window.h), (20, 24, 20, 24));
    nine(fb, FRAME, 0, f, (6, 6, 39, 6));
    let font = crate::text::segoe(g.letters_px, false);
    let cross = CROSSES[match g.dpi.quarters() {
        ..=4 => 0,
        5 => 1,
        6 | 7 => 2,
        _ => 3,
    }];
    for (i, (e, w)) in l.entries.iter().zip(windows).enumerate() {
        let hot = pointer.entry == Some(i);
        let m = (3, 3, 3, 6);
        if w.front {
            nine(fb, ENTRY, FRONT, e.entry, m);
        }
        if hot {
            nine(fb, ENTRY, HOT, e.entry, m);
            if pointer.down && !pointer.on_close {
                nine(fb, ENTRY, PRESSED, e.entry, m);
            }
        }
        let p = e.picture;
        nine(fb, BORDER, 0, Rect::new(p.x - 1, p.y - 1, p.w + 3, p.h + 3), (2, 3, 2, 3));
        if let Some(icon) = w.icon {
            let icon = if icon.width > g.icon || icon.height > g.icon { &icon.downscaled(g.icon) } else { icon };
            fb.draw_icon(icon, e.icon.x + (g.icon - icon.width) / 2, e.icon.y + (g.icon - icon.height) / 2);
        }
        let end = if hot { e.close.x - 5 } else { e.close.right() };
        let title = font.elide(w.title, end - e.title_x);
        font.draw_composited(fb, e.title_x, e.title_y, &title, TITLE);
        if hot {
            let state = match (pointer.on_close, pointer.down) {
                (true, true) => 2,
                (true, false) => 1,
                _ => 0,
            };
            nine(fb, CLOSE, state, e.close, (2, 2, 5, 7));
            let (cx, cy) = (e.close.x + (e.close.w - cross.w) / 2, e.close.y + (e.close.h - cross.h) / 2);
            for y in 0..cross.h {
                for x in 0..cross.w {
                    fb.over_premultiplied(cx + x, cy + y, cross.px(x, state * cross.h + y));
                }
            }
        }
    }
}

/// The entry at (x, y) in the window, and whether the point is on its close button (which shows
/// only on the entry under the pointer).
pub fn entry_at(l: &Layout, x: i32, y: i32) -> Option<(usize, bool)> {
    l.entries.iter().position(|e| e.entry.contains(x, y)).map(|i| (i, l.entries[i].close.contains(x, y)))
}

/// What a press or release at (x, y) acts on: the entry as it is painted now (`now`: mid-slide or
/// mid-regroup the window and its entries stand between two places), and its close button only
/// while that button is drawn (`close_drawn`: not while the previews slide from another button's,
/// when no entry lights). An outside review of 2026-12-12, finding 25: the final places were hit
/// while the moving ones were painted, and an invisible close button could ask a window to close.
pub fn target_at(now: &Layout, close_drawn: bool, x: i32, y: i32) -> Option<(usize, bool)> {
    entry_at(now, x, y).map(|(i, on_close)| (i, on_close && close_drawn))
}

/// The previews as last PRESENTED to the screen: the layout drawn, the window each entry showed
/// (its id), and whether the close buttons were drawn. A press and a release go by this (an outside
/// review of 2026-12-12, fifth round, item 6: "as painted now" was the layout
/// worked out from the clock at the mouse event, or a new set of windows taken before any frame
/// showed it, while the screen still showed the last frame presented).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presented {
    pub layout: Layout,
    pub windows: Vec<isize>,
    pub close_drawn: bool,
}

impl Presented {
    /// The window whose entry the person sees at (x, y) of the previews' window, and whether on its
    /// close button (only while it was drawn).
    pub fn hit(&self, x: i32, y: i32) -> Option<(isize, bool)> {
        let (i, on_close) = target_at(&self.layout, self.close_drawn, x, y)?;
        Some((*self.windows.get(i)?, on_close))
    }
}

/// The previews' see-through share (of 255) `ms` after they began to show: about 120 ms, quick
/// then slow (the VM's films at 150%, 24 ms a frame: .47 .70 .87 .97 1).
pub fn fade_in(ms: u32) -> u8 {
    const STEPS: [(u32, u32); 6] = [(0, 0), (24, 120), (48, 179), (72, 222), (96, 247), (120, 255)];
    along(&STEPS, ms)
}

/// The share `ms` after they began to go (the pointer gone for `HIDE_AFTER_MS`): about 150 ms,
/// slow then quick (the same films: .97 .87 .58 .30 .12 0).
pub fn fade_out(ms: u32) -> u8 {
    const STEPS: [(u32, u32); 7] = [(0, 255), (24, 247), (48, 222), (72, 148), (96, 77), (120, 31), (144, 0)];
    along(&STEPS, ms)
}

/// How long the pointer rests on a button before its previews show, and how long they stay once it
/// left the button and the previews (the VM's films at 150%).
pub const SHOW_AFTER_MS: u32 = 500;
pub const HIDE_AFTER_MS: u32 = 500;

/// The pointer moved on to another button while the previews show: after `SLIDE_AFTER_MS` they
/// take that button's windows and slide over `SLIDE_MS`, quick then slow (`slid`), the old pictures
/// fading out as the new ones fade in alike (the VM's films at 100%, both ways: 2 at 4 ms a pixel
/// of a quarter of the screen, within 3% of 1 - (1 - t)^2 from 304 ms over 365 ms).
pub const SLIDE_AFTER_MS: u32 = 300;
pub const SLIDE_MS: f32 = 365.0;

/// How far the previews slid (0 to 1) `ms` after they began.
pub fn slid(ms: f32) -> f32 {
    let t = (ms / SLIDE_MS).clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

/// How far below their place the previews stand at the share `alpha` of a fade: they rise as they
/// fade in and sink as they fade out, 16 pixels at 100% from nothing to whole (the VM's films at
/// 100%, 60 a second: 10 at .30, 6 at .69, 3 at .87, 1 at .97 in; 4 at .79, 9 at .57, 14 at .29,
/// 16 at .02 out).
pub fn sunk(dpi: Dpi, alpha: u8) -> i32 {
    (16 * dpi.quarters() * (255 - i32::from(alpha)) + 4 * 255 / 2) / (4 * 255)
}

/// A window of the shown button closed or opened: its entry goes (or comes) at once and the
/// previews take their new width over `REGROUP_MS`, slow, quick then slow (`regrouped`), the
/// entries on either side of the gap moving with the frame's edges (the VM's films at 100%, 3
/// windows to 2 and 2 to 3: .22-.36 at 100-120 ms, .65-.84 at 190-200 ms, .97-.99 at 260-270
/// ms). The last window closing takes them away at once.
pub const REGROUP_MS: f32 = 280.0;

/// How far the previews went to their new width (0 to 1) `ms` after a window closed or opened.
pub fn regrouped(ms: f32) -> f32 {
    let t = (ms / REGROUP_MS).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The previews `p` of the way from `from` to `to` (the same button's after a window closed or
/// opened): the window as `between`, each entry of `to` from where `from` showed it (`was[i]`, its
/// index there) to its place; a new entry stays with the frame's right edge.
pub fn regroup(from: &Layout, to: &Layout, was: &[Option<usize>], p: f32) -> Layout {
    let mut now = between(from, to, p);
    let (dx, _) = shift(to, now.frame);
    for (i, e) in now.entries.iter_mut().enumerate() {
        let x = match was.get(i).copied().flatten().and_then(|j| from.entries.get(j)) {
            // Its place on the screen, from the old to the new, in the moving window.
            Some(old) => {
                let (a, b) = (from.window.x + old.entry.x, to.window.x + to.entries[i].entry.x);
                a + ((b - a) as f32 * p).round() as i32 - now.window.x - to.entries[i].entry.x
            }
            None => now.frame.w - to.frame.w,
        };
        let d = x - dx;
        for r in [&mut e.entry, &mut e.picture, &mut e.icon, &mut e.close] {
            r.x += d;
        }
        e.title_x += d;
    }
    now
}

/// How far `l`'s entries move to stand in a frame `frame`: centred across, kept at its bottom.
fn shift(l: &Layout, frame: Rect) -> (i32, i32) {
    ((frame.w - l.frame.w) / 2, frame.h - l.frame.h)
}

/// The previews `p` of the way (`slid`) from `from`'s place to `to`'s: the window's place and size
/// in between (its bottom too), `to`'s entries in its frame (`shift`); `to` itself at 1.
pub fn between(from: &Layout, to: &Layout, p: f32) -> Layout {
    let mix = |a: i32, b: i32| a + ((b - a) as f32 * p).round() as i32;
    let (a, b) = (from.window, to.window);
    let (w, h) = (mix(a.w, b.w), mix(a.h, b.h));
    let window = Rect::new(mix(a.x, b.x), mix(a.bottom(), b.bottom()) - h, w, h);
    let frame = Rect::new(to.frame.x, to.frame.y, w - (b.w - to.frame.w), h - (b.h - to.frame.h));
    let (dx, dy) = shift(to, frame);
    let entries = to
        .entries
        .iter()
        .map(|e| {
            let m = |r: Rect| Rect::new(r.x + dx, r.y + dy, r.w, r.h);
            Entry { entry: m(e.entry), picture: m(e.picture), icon: m(e.icon), close: m(e.close), title_x: e.title_x + dx, title_y: e.title_y + dy }
        })
        .collect();
    Layout { geo: to.geo, window, frame, entries }
}

/// Where `from`'s pictures stand in `now` (`between`'s), as its entries do.
pub fn pictures_in(from: &Layout, now: &Layout) -> Vec<Rect> {
    let (dx, dy) = shift(from, now.frame);
    from.entries.iter().map(|e| Rect::new(e.picture.x + dx, e.picture.y + dy, e.picture.w, e.picture.h)).collect()
}

fn along(steps: &[(u32, u32)], ms: u32) -> u8 {
    let k = steps.iter().rposition(|s| s.0 <= ms).unwrap_or(0);
    let (t0, a0) = steps[k];
    let Some(&(t1, a1)) = steps.get(k + 1) else { return a0 as u8 };
    let (a0, a1) = (i64::from(a0), i64::from(a1));
    (a0 + (a1 - a0) * i64::from(ms - t0) / i64::from(t1 - t0)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Rect {
        Rect::new(0, 0, 3024, 1702)
    }

    /// The VM at 175%: a 576 x 338 client shown 324 x 190, the frame 409 wide, 8 above the bar,
    /// the picture 27 in from its entry (the VM's capture `d175-x600`).
    #[test]
    fn one_window_at_175_percent_is_the_vms() {
        let l = layout(Dpi::P175, &[(576, 338)], Rect::new(369, 1638, 56, 64), 1638, screen()).unwrap();
        let e = l.entries[0];
        assert_eq!((l.frame.w, l.frame.h), (409, 289));
        assert_eq!(l.window.y + l.frame.bottom(), 1638 - 8);
        assert_eq!((e.picture.w, e.picture.h), (324, 190));
        assert_eq!(e.picture.x - e.entry.x, 27);
        assert_eq!(e.picture.y - l.frame.y, 68);
        assert_eq!((e.icon.x - l.frame.x, e.icon.y - l.frame.y), (30, 30));
        assert_eq!((e.close.right() - e.entry.right(), e.close.w), (-14, 25));
        assert_eq!((e.title_x - e.icon.x, e.title_y - e.icon.y), (33, -1));
    }

    /// Wide windows are cut to the widest picture; small ones are shown as they are.
    #[test]
    fn pictures_shrink_to_fit_and_never_grow() {
        let g = Geo::of(Dpi::P175);
        assert_eq!(g.picture_size(976, 238), (349, 85));
        assert_eq!(g.picture_size(172, 75), (172, 75));
        assert_eq!(Geo::of(Dpi::P150).picture_size(576, 338), (278, 163));
        // 584 x 362 at 100%: 177.46 wide, 18 in from the entry (the VM's `b100`).
        let g = Geo::of(Dpi::P100);
        assert_eq!((g.picture_size(584, 362), g.picture_in(584, 362)), ((177, 110), 18));
        assert_eq!(Geo::of(Dpi::P175).picture_in(576, 338), 27);
    }

    /// Three windows at 175% stand from the screen's left edge, the shadow included (`d175-s3`).
    #[test]
    fn a_row_stays_on_the_screen() {
        let l = layout(Dpi::P175, &[(576, 338); 3], Rect::new(369, 1638, 56, 64), 1638, screen()).unwrap();
        assert_eq!((l.window.x + l.frame.x, l.frame.w), (13, 1169));
        assert!(layout(Dpi::P175, &[(576, 338); 9], Rect::new(369, 1638, 56, 64), 1638, screen()).is_none());
    }

    /// From one button's previews to another's: the window between the two places, its bottom on
    /// the bar's gap; the new entries in the moving frame, the old pictures carried along.
    #[test]
    fn the_previews_slide_from_button_to_button() {
        let one = layout(Dpi::P100, &[(584, 362)], Rect::new(240, 1040, 62, 40), 1040, screen()).unwrap();
        let two = layout(Dpi::P100, &[(584, 362), (300, 500)], Rect::new(430, 1040, 62, 40), 1040, screen()).unwrap();
        assert_eq!(between(&one, &two, 1.0), two);
        let start = between(&one, &two, 0.0);
        assert_eq!((start.window, start.frame), (one.window, one.frame));
        assert_eq!(pictures_in(&one, &start), [one.entries[0].picture]);
        let half = between(&one, &two, 0.5);
        assert_eq!(half.window.bottom(), two.window.bottom());
        assert!(half.window.x > one.window.x.min(two.window.x) && half.window.w > one.window.w && half.window.w < two.window.w);
        assert_eq!(half.entries[0].entry.y - half.frame.y - (half.frame.h - two.frame.h), two.entries[0].entry.y - two.frame.y);
        assert_eq!((slid(0.0), slid(SLIDE_MS), slid(1000.0)), (0.0, 1.0, 1.0));
        assert!(slid(SLIDE_MS / 2.0) > 0.7, "quick at first");
    }

    /// The previews rise 16 pixels at 100% as they fade in and sink as they fade out (the VM's films).
    #[test]
    fn the_previews_rise_as_they_show() {
        assert_eq!((sunk(Dpi::P100, 0), sunk(Dpi::P100, 255)), (16, 0));
        // The films' pairs within a pixel or two: 10 at .30, 6 at .69, 3 at .87.
        assert_eq!([77, 176, 222].map(|a| sunk(Dpi::P100, a)), [11, 5, 2]);
        assert_eq!(sunk(Dpi::P150, 0), 24);
    }

    /// The fifth round's item 6: the row A, B, C is on the screen; A closes, the previews take B and
    /// C and their clock runs on, but no new frame has been presented yet (rendering fell behind).
    /// A press goes by what was presented: each painted entry gives its own window, by identity;
    /// the layout of the clock would hit the new row's places with the new windows (A cannot be
    /// hit at all, and another entry's place gives another window).
    #[test]
    fn a_press_goes_by_the_frame_presented_not_the_clock() {
        let button = Rect::new(440, 1040, 62, 40);
        let three = layout(Dpi::P100, &[(584, 362); 3], button, 1040, screen()).unwrap();
        let two = layout(Dpi::P100, &[(584, 362); 2], button, 1040, screen()).unwrap();
        let (a, b, c) = (101isize, 102isize, 103isize);
        let shown = Presented { layout: three.clone(), windows: vec![a, b, c], close_drawn: true };
        let now_windows = [b, c];
        let mut differs = false;
        for (i, want) in [a, b, c].into_iter().enumerate() {
            let e = three.entries[i].entry;
            let (x, y) = (e.x + e.w / 2, e.y + e.h / 2);
            assert_eq!(shown.hit(x, y), Some((want, false)), "entry {i}: the window painted there");
            let by_clock = target_at(&two, true, x, y).map(|(k, on)| (now_windows[k], on));
            differs |= by_clock != Some((want, false));
            let close = three.entries[i].close;
            assert_eq!(shown.hit(close.x + 1, close.y + 1), Some((want, true)), "its close button");
        }
        assert!(differs, "the clock's layout hits another window somewhere: the hole this closes");
        // While the previews slide, no close button is drawn and none acts.
        let sliding = Presented { close_drawn: false, ..shown.clone() };
        let close = three.entries[1].close;
        assert_eq!(sliding.hit(close.x + 1, close.y + 1), Some((b, false)));
        // Off every entry: nothing.
        assert_eq!(shown.hit(-5, -5), None);
    }

    /// Three windows to two (the second closed, the VM's `pvk`): the window narrows about its
    /// middle from 3 entries to 2, the first entry moving with the left edge, the third with the
    /// right; from 2 to 3, the new entry comes in at the right edge.
    #[test]
    fn a_closed_window_leaves_the_row_closing_up() {
        let button = Rect::new(440, 1040, 62, 40);
        let three = layout(Dpi::P100, &[(584, 362); 3], button, 1040, screen()).unwrap();
        let two = layout(Dpi::P100, &[(584, 362); 2], button, 1040, screen()).unwrap();
        let was = [Some(0), Some(2)];
        assert_eq!(regroup(&three, &two, &was, 1.0), two);
        let start = regroup(&three, &two, &was, 0.0);
        let on_screen = |l: &Layout, i: usize| l.window.x + l.entries[i].entry.x;
        assert_eq!((start.window, on_screen(&start, 0), on_screen(&start, 1)), (three.window, on_screen(&three, 0), on_screen(&three, 2)));
        let half = regroup(&three, &two, &was, 0.5);
        assert_eq!(on_screen(&half, 0) - half.window.x - half.frame.x, three.entries[0].entry.x - three.frame.x);
        assert_eq!(half.window.right() - on_screen(&half, 1), three.window.right() - on_screen(&three, 2));
        let back = regroup(&two, &three, &[Some(0), Some(1), None], 0.5);
        assert_eq!(back.window.right() - on_screen(&back, 2), three.window.right() - on_screen(&three, 2));
        // Slow, quick then slow over 280 ms: the films' .22-.36 at 100-120 ms, .65-.84 at 190-200.
        assert_eq!((regrouped(0.0), regrouped(REGROUP_MS), regrouped(1000.0)), (0.0, 1.0, 1.0));
        assert!((0.22..0.4).contains(&regrouped(110.0)) && (0.65..0.85).contains(&regrouped(195.0)) && regrouped(265.0) > 0.97);
    }

    /// Close A in a row A, B, C, then press and release on B where it is painted while the row
    /// closes up (an outside review of 2026-12-12, finding 25): the entry painted there is B (index
    /// 0 among the windows now), never the one the final places put there; and no close button acts
    /// while none is drawn.
    #[test]
    fn a_click_acts_on_the_entry_painted_where_it_landed() {
        let button = Rect::new(440, 1040, 62, 40);
        let three = layout(Dpi::P100, &[(584, 362); 3], button, 1040, screen()).unwrap();
        let two = layout(Dpi::P100, &[(584, 362); 2], button, 1040, screen()).unwrap();
        // A (0) closed: B and C were 1 and 2.
        let now = regroup(&three, &two, &[Some(1), Some(2)], 0.0);
        // The middle of B as painted, in the window's pixels.
        let b = now.entries[0].picture;
        let (x, y) = (b.x + b.w / 2, b.y + b.h / 2);
        // The window now stands where it was painted (`now.window`): the pointer is relative to it.
        assert_eq!(target_at(&now, true, x, y), Some((0, false)), "B, as painted");
        // The old way: the same point of the window against the final layout.
        assert_ne!(entry_at(&two, x, y).map(|e| e.0), Some(0), "the final places put another entry (or none) there");
        // A close button not drawn does not act; drawn, it does.
        let c = now.entries[0].close;
        let (cx, cy) = (c.x + c.w / 2, c.y + c.h / 2);
        assert_eq!(target_at(&now, false, cx, cy), Some((0, false)));
        assert_eq!(target_at(&now, true, cx, cy), Some((0, true)));
    }

    #[test]
    fn fades_go_from_nothing_to_whole_and_back() {

        assert_eq!((fade_in(0), fade_in(120), fade_in(500)), (0, 255, 255));
        assert_eq!((fade_out(0), fade_out(144), fade_out(400)), (255, 0, 0));
        assert!(fade_in(60) > fade_in(30) && fade_out(60) < fade_out(30));
    }
}
