//! Windows 7's small box of hidden notification icons, which the arrow at the notification area's
//! left end opens (brief 125; the owner: "that little button by the sys tray does nothing when
//! clicked though the mouseover graphics are right").
//!
//! Which icons are hidden is Bevel95's own rule, PROVISIONAL (`split`): Windows 11 keeps its own
//! choice only in an undocumented place, which Bevel95 does not read. Bevel95's own speaker,
//! network and battery icons always stay on the bar; of the other icons, in the order they were
//! added (newest last), the first `SHOWN_OTHERS` stay and the rest go into the box.
//!
//! The box, measured on the owner's Windows 7 at 100% (`win7-truecolor-tray-arrow-open`, two
//! icons) and under Aero on Windows 7 Ultimate SP1 at 100, 125, 150, 175 and 200% (2026-12-09, one
//! and five icons): a white face, the icons at the scale's notification icon size
//! (`Dpi::tray_icon`) in cells twice that, as many columns as the square root rounded up, then
//! rows; round the cells 8 columns left, 10 right, 7 rows above and 7 below at every scale, the
//! face at least as wide as the link and 31 (the link's width 66, 79, 96, 113, 128), the cells
//! centred in it. Under them Windows' "Customize..." band (GitHub issue 13): 43, 48, 53, 58, 60
//! rows to the bottom, its first five a light blue fading (CCD9EA, D9E3F0, E8EEF7, EDF2F9,
//! F0F4FA), then F1F5FB; the link in 0066CC, Segoe UI with ClearType, centred (its ink one column
//! right of the middle place), its ink 17, 19, 21, 22, 23 rows down the band. Round the face the
//! Basic box has a one-pixel frame 646464, its bottom row on the row above the bar; the Aero one
//! DWM's frame and shadow (`flyout`), its window 8, 10, 12, 14, 16 rows above the bar (`aero_gap`).
//! Both centred on the arrow's picture. Windows 7 Basic's box keeps the sizes it had before those
//! measures (100%'s margins 15, 18, 7, 7, band 43, link at 17, 17, scaled at the others), which
//! agree with Aero's at 100% for two icons; only the Aero box follows the measures above.
//!
//! Under the pointer an icon's whole cell has the box the bar's icons have (TrayNotify::Toolbar,
//! picture 1061, fading in and out in four steps; pressed, its pressed state): measured exact on
//! Windows 7 at 150%, over the white face.

use super::{Dpi, Press, flyout};
use crate::fb::{Framebuffer, Icon, Rect};

/// How many of the other programs' icons stay on the bar, first come first: none, as on a fresh
/// Windows 7 (the owner's own: only the network and volume icons on the bar, the Safely Remove
/// Hardware and Action Center icons in the box). PROVISIONAL, Bevel95's own rule.
pub const SHOWN_OTHERS: usize = 0;

/// The frame and the face (a capture at 100%).
pub const FRAME: u32 = 0xFF64_6464;
pub const FACE: u32 = 0xFFFF_FFFF;
/// The Customize band: its fading first rows, its colour, the link's colour and words.
const BAND_FADE: [u32; 5] = [0xFFCC_D9EA, 0xFFD9_E3F0, 0xFFE8_EEF7, 0xFFED_F2F9, 0xFFF0_F4FA];
pub const BAND: u32 = 0xFFF1_F5FB;
pub const LINK: u32 = 0xFF00_66CC;
pub const CUSTOMIZE: &str = "Customize...";
/// Windows 7 Basic's band's rows at 100%, and where the link's ink begins in it.
const BAND_H: i32 = 43;
const LINK_X: i32 = 17;
const LINK_Y: i32 = 17;
/// Aero's, round the cells: columns left and right, rows above and below (every scale).
const GRID_LEFT: i32 = 8;
const GRID_RIGHT: i32 = 10;
const GRID_TOP: i32 = 7;
const GRID_BOTTOM: i32 = 7;

/// The notification icons that stay on the bar and those that go into the box, as indices into
/// the icons in their order on the bar (`own[i]`: Bevel95's own speaker, network or battery,
/// always on the bar): of the others, the first `shown_others` stay, the rest go, in their order.
pub fn split(own: &[bool], shown_others: usize) -> (Vec<usize>, Vec<usize>) {
    let mut others = 0;
    let (mut bar, mut hidden) = (Vec::new(), Vec::new());
    for (i, &is_own) in own.iter().enumerate() {
        if is_own || others < shown_others {
            bar.push(i);
        } else {
            hidden.push(i);
        }
        if !is_own {
            others += 1;
        }
    }
    (bar, hidden)
}

/// Where everything of the box goes, from its top-left corner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxLayout {
    pub width: i32,
    pub height: i32,
    /// Each icon's cell (where the pointer reaches it), in the icons' order.
    pub cells: Vec<Rect>,
    /// Each icon's picture, centred in its cell.
    pub icons: Vec<Rect>,
    pub columns: usize,
    pub rows: usize,
    /// The Customize band (inside the frame) and its link's words (where a click opens the choice).
    pub band: Rect,
    pub customize: Rect,
    /// Where the link's letters are drawn from (their cell's top-left corner), and their size.
    pub customize_at: (i32, i32),
    pub letters_px: i32,
}

/// A 100% length at the scale, rounded (Windows 7 Basic's box).
fn scaled(dpi: Dpi, v: i32) -> i32 {
    (v * dpi.quarters() + 2) / 4
}

/// The columns of a box of `n` icons: the square root rounded up (two icons in a row, as on the
/// owner's PC; PROVISIONAL beyond).
pub fn columns(n: usize) -> usize {
    let mut c = 1;
    while c * c < n {
        c += 1;
    }
    c
}

/// The box for `n` icons at `dpi`: under `aero` Windows 7's Aero box inside DWM's frame
/// (`flyout::border`), else Windows 7 Basic's in its one-pixel frame, as it was measured at 100%
/// and scaled at the others; everything from the window's top-left corner.
pub fn layout(dpi: Dpi, n: usize, aero: bool) -> BoxLayout {
    let icon = dpi.tray_icon();
    let cell = 2 * icon;
    let columns = columns(n);
    let rows = n.div_ceil(columns).max(1);
    let cells_w = columns as i32 * cell;
    // The frame, the face's width, the cells' left, their margins above and below, the band's
    // rows, and the link's ink in the band.
    let (edge, face, left, (above, below), band_h, ink) = if aero {
        let edge = flyout::border(dpi);
        let link = dpi.measured([66, 79, 96, 113, 128]);
        let grid = GRID_LEFT + cells_w + GRID_RIGHT;
        let face = grid.max(link + 31);
        let ink = (edge + (face - link) / 2 + 1, dpi.measured([17, 19, 21, 22, 23]));
        (edge, face, edge + (face - grid) / 2 + GRID_LEFT, (GRID_TOP, GRID_BOTTOM), dpi.measured([43, 48, 53, 58, 60]), ink)
    } else {
        let (l, r) = (scaled(dpi, 15), scaled(dpi, 18));
        (1, l + cells_w + r, 1 + l, (scaled(dpi, 7), scaled(dpi, 7)), scaled(dpi, BAND_H), (scaled(dpi, LINK_X), scaled(dpi, LINK_Y)))
    };
    let width = 2 * edge + face;
    let top = edge + above;
    let band = Rect::new(edge, top + rows as i32 * cell + below, face, band_h);
    let height = band.bottom() + edge;
    let cells: Vec<Rect> = (0..n)
        .map(|i| Rect::new(left + (i % columns) as i32 * cell, top + (i / columns) as i32 * cell, cell, cell))
        .collect();
    let icons = cells.iter().map(|c| Rect::new(c.x + (cell - icon) / 2, c.y + (cell - icon) / 2, icon, icon)).collect();
    // The link's ink; the letters' cell starts above and left of it by the font's own margins.
    let font = dpi.letters(false);
    let (ink_x, ink_y) = (ink.0, band.y + ink.1);
    let (dx, dy) = ink_offset(font, CUSTOMIZE);
    let customize_at = (ink_x - dx, ink_y - dy);
    let customize = Rect::new(customize_at.0, customize_at.1, font.measure(CUSTOMIZE), font.height);
    BoxLayout { width, height, cells, icons, columns, rows, band, customize, customize_at, letters_px: dpi.segoe_px() }
}

/// Where the first ink of `text` drawn at (0, 0) is: its leftmost column and its top row.
pub(super) fn ink_offset(font: &crate::text::Font, text: &str) -> (i32, i32) {
    let mut fb = Framebuffer::new(font.measure(text) + 4, font.height + 4, 0);
    font.draw(&mut fb, 0, 0, text, LINK);
    let ink = |x: i32, y: i32| fb.get(x, y) != 0;
    let left = (0..fb.width).find(|&x| (0..fb.height).any(|y| ink(x, y))).unwrap_or(0);
    let top = (0..fb.height).find(|&y| (0..fb.width).any(|x| ink(x, y))).unwrap_or(0);
    (left, top)
}

/// Where the box (`w` x `h`) stands on the screen: centred on the column `centre` (the arrow's
/// picture's middle: `super::overflow_centre`), its bottom row on the row above `bottom` (the bar's
/// top, less `aero_gap` under Aero), kept inside `screen`.
pub fn place(centre: i32, bottom: i32, w: i32, h: i32, screen: Rect) -> (i32, i32) {
    let x = (centre - (w - 1) / 2).clamp(screen.x, (screen.right() - w).max(screen.x));
    (x, bottom - h)
}

/// The rows between the Aero box's window and the bar (8 at 100%, scaled: 8, 10, 12, 14, 16).
pub const fn aero_gap(dpi: Dpi) -> i32 {
    2 * dpi.quarters()
}

/// The icon whose cell holds the point (x, y) of the box.
pub fn icon_at(l: &BoxLayout, x: i32, y: i32) -> Option<usize> {
    l.cells.iter().position(|c| c.contains(x, y))
}

/// Paints the Basic box into `fb` (at least `l.width` x `l.height`): the frame, the face, each icon's
/// cell in its state (`boxes`, in the icons' order, as `SevenBar::tray_boxes`), each icon at the
/// scale's size (a picture of another size shrunk or enlarged by averaging, as on the bar).
pub fn paint(fb: &mut Framebuffer, l: &BoxLayout, icons: &[Option<Icon>], boxes: &[(Press, u8)]) {
    fb.fill(Rect::new(0, 0, l.width, l.height), FACE);
    paint_band(fb, l.band);
    // The link's letters: Windows 7's Segoe UI at the box's scale.
    let font = crate::text::segoe(l.letters_px, false);
    font.draw(fb, l.customize_at.0, l.customize_at.1, CUSTOMIZE, LINK);
    fb.frame(Rect::new(0, 0, l.width, l.height), FRAME, FRAME);
    for (&(press, lit), &cell) in boxes.iter().zip(&l.cells) {
        super::lay_box(fb, super::TRAY_BOX_PIC, 31, press, lit, cell, 1);
    }
    for (icon, r) in icons.iter().zip(&l.icons) {
        let Some(icon) = icon else { continue };
        let pic = if (icon.width, icon.height) == (r.w, r.h) { icon.clone() } else { icon.downscaled(r.w) };
        fb.draw_icon(&pic, r.x + (r.w - pic.width) / 2, r.y + (r.h - pic.height) / 2);
    }
}

/// Paints a flyout's link band over `band`: its fading first rows, then its colour (the box's, a
/// Jump List's tasks).
pub(super) fn paint_band(fb: &mut Framebuffer, band: Rect) {
    fb.fill(band, BAND);
    for (k, &c) in BAND_FADE.iter().enumerate() {
        fb.fill(Rect::new(band.x, band.y + k as i32, band.w, 1), c);
    }
}

/// Paints the Aero box into `fb`, the window's picture with DWM's shadow round it (`flyout::SHADOW`
/// wider and higher than the layout): DWM's frame over `glass`, the window's glass without its
/// reflection (`l.width` x `l.height`), for a window at `at` on its screen of `screen` pixels; the
/// face and what is on it as `paint`.
#[allow(clippy::too_many_arguments)]
pub fn paint_aero(
    fb: &mut Framebuffer,
    dpi: Dpi,
    l: &BoxLayout,
    glass: &Framebuffer,
    at: (i32, i32),
    screen: (i32, i32),
    icons: &[Option<Icon>],
    boxes: &[(Press, u8)],
) {
    let [left, top, ..] = flyout::SHADOW;
    flyout::paint(fb, dpi, left, top, l.width, l.height, glass, at, screen);
    let mut window = Framebuffer::new(l.width, l.height, 0);
    paint(&mut window, l, icons, boxes);
    let e = flyout::border(dpi);
    fb.blit_part(&window, Rect::new(e, e, l.width - 2 * e, l.height - 2 * e), left + e, top + e);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Which icons stay and which go: Bevel95's own always stay, wherever they stand; of the
    /// others the first `count` stay, in their order (newest last), the rest go in their order.
    #[test]
    fn own_icons_stay_and_the_rest_go_after_the_count() {
        // speaker, network (own), then three programs' icons in the order they came, a battery
        // (own) after them.
        let own = [true, true, false, false, false, true];
        assert_eq!(split(&own, 0), (vec![0, 1, 5], vec![2, 3, 4]));
        assert_eq!(split(&own, 1), (vec![0, 1, 2, 5], vec![3, 4]));
        assert_eq!(split(&own, 2), (vec![0, 1, 2, 3, 5], vec![4]));
        assert_eq!(split(&own, 3), (vec![0, 1, 2, 3, 4, 5], vec![]));
        assert_eq!(split(&own, 9), (vec![0, 1, 2, 3, 4, 5], vec![]));
        // Nothing but Bevel95's own: nothing to hide (the arrow is not drawn).
        assert!(split(&[true, true], SHOWN_OTHERS).1.is_empty());
        assert_eq!(split(&[], 0), (vec![], vec![]));
        // The rule as shipped: only Bevel95's own on the bar, as a fresh Windows 7.
        assert_eq!(SHOWN_OTHERS, 0);
    }

    /// The box at 100% as the owner's capture (two icons: 99 wide, 91 high with the Customize band
    /// from row 47, the icons at 24 and 56 from its left, 16 from its top, the link's ink at 17, 64);
    /// the Aero box's face at every scale as Windows 7's (one and five icons); the grid of more icons.
    #[test]
    fn the_box_is_laid_out_at_every_scale() {
        let l = layout(Dpi::P100, 2, false);
        assert_eq!((l.width, l.height, l.columns, l.rows), (99, 91, 2, 1));
        assert_eq!(l.band, Rect::new(1, 47, 97, 43));
        assert_eq!(l.icons, [Rect::new(24, 16, 16, 16), Rect::new(56, 16, 16, 16)]);
        assert_eq!(l.cells[1], Rect::new(48, 8, 32, 32));
        let mut fb = Framebuffer::new(l.width, l.height, 0);
        paint(&mut fb, &l, &[None, None], &[]);
        let ink = |x: i32, y: i32| fb.get(x, y) != BAND;
        let band = (64..73).flat_map(|y| (2..97).map(move |x| (x, y)));
        assert_eq!(band.clone().filter(|&(x, y)| ink(x, y)).map(|(x, _)| x).min(), Some(17), "the link's ink from column 17");
        assert!((2..97).any(|x| ink(x, 64)) && !(2..97).any(|x| ink(x, 63)), "from row 64");
        assert!(l.customize.contains(30, 68), "a click on the words reaches the link");
        // Windows 7's Aero boxes (their faces, inside the frame): one icon and five.
        let faces = [
            (Dpi::P100, 1, 97, 89),
            (Dpi::P100, 5, 114, 121),
            (Dpi::P125, 1, 110, 102),
            (Dpi::P125, 5, 138, 142),
            (Dpi::P150, 1, 127, 115),
            (Dpi::P150, 5, 162, 163),
            (Dpi::P175, 1, 144, 128),
            (Dpi::P200, 1, 159, 138),
            (Dpi::P200, 5, 210, 202),
        ];
        for (dpi, n, w, h) in faces {
            let e = flyout::border(dpi);
            let l = layout(dpi, n, true);
            assert_eq!((l.width - 2 * e, l.height - 2 * e), (w, h), "{dpi:?}, {n} icons");
        }
        // Windows 7 Basic's box, as before: 150% and 200% by the rule.
        let l = layout(Dpi::P150, 2, false);
        assert_eq!((l.width, l.height), (2 + 23 + 96 + 27, 1 + 11 + 48 + 11 + 65 + 1));
        assert_eq!(l.icons[0], Rect::new(1 + 23 + 12, 1 + 11 + 12, 24, 24));
        let l = layout(Dpi::P200, 2, false);
        assert_eq!((l.width, l.height), (2 + 30 + 128 + 36, 1 + 14 + 64 + 14 + 86 + 1));
        assert_eq!(l.icons[1], Rect::new(1 + 30 + 64 + 16, 1 + 14 + 16, 32, 32));
        // One icon: one cell; five: three columns, two rows.
        assert_eq!((layout(Dpi::P100, 1, false).width, layout(Dpi::P100, 1, false).columns), (67, 1));
        let five = layout(Dpi::P100, 5, false);
        assert_eq!((five.columns, five.rows, five.height), (3, 2, 1 + 7 + 64 + 7 + 43 + 1));
        assert_eq!(five.icons[3], Rect::new(24, 16 + 32, 16, 16));
        assert_eq!(icon_at(&five, 50, 50), Some(4));
        assert_eq!(icon_at(&five, 2, 2), None);
        // Placed as on the owner's PC: centred on the arrow's picture (zone 864: column 874), its
        // bottom row above the bar (728), inside the screen; the Aero one 8 rows higher at 100%.
        let screen = Rect::new(0, 0, 1024, 768);
        assert_eq!(place(874, 728, 99, 48, screen), (825, 680));
        assert_eq!(place(1010, 728, 99, 48, screen), (925, 680));
        assert_eq!(place(10, 728, 99, 48, screen), (0, 680));
        assert_eq!([Dpi::P100, Dpi::P125, Dpi::P150, Dpi::P175, Dpi::P200].map(aero_gap), [8, 10, 12, 14, 16]);
    }

    /// The Aero box: DWM's frame and shadow round the face (Windows 7's pixels at 100% over a black
    /// screen, Twilight: `flyout`), the face and its icons inside.
    #[test]
    fn the_aero_box_wears_dwms_frame() {
        let l = layout(Dpi::P100, 1, true);
        assert_eq!((l.width, l.height), (113, 105));
        let [left, top, right, bottom] = flyout::SHADOW;
        let mut fb = Framebuffer::new(l.width + left + right, l.height + top + bottom, 0xFF00_0000);
        let red = Icon { width: 16, height: 16, pixels: vec![0xFFFF_0000; 256] };
        let glass = Framebuffer::new(l.width, l.height, 0xFF00_2761);
        paint_aero(&mut fb, Dpi::P100, &l, &glass, (1705, 927), (1920, 1080), &[Some(red)], &[]);
        let at = |x: i32, y: i32| fb.get(left + x, top + y) & 0xFF_FFFF;
        assert_eq!([at(7, 40), at(56, 103), at(8, 8), at(l.icons[0].x, l.icons[0].y)], [0x0E1F37, 0xCFD7E1, 0xFFFFFF, 0xFF0000]);
        assert_eq!(fb.get(0, 0), 0xFF00_0000, "the shadow's corner over black");
    }

    /// The face is white in a one-pixel frame; an icon of another size is drawn at the box's size.
    #[test]
    fn the_box_paints_its_frame_face_and_icons() {
        let l = layout(Dpi::P150, 1, false);
        let mut fb = Framebuffer::new(l.width, l.height, 0);
        let red = Icon { width: 16, height: 16, pixels: vec![0xFFFF_0000; 256] };
        paint(&mut fb, &l, &[Some(red)], &[]);
        assert_eq!(fb.get(0, 0), FRAME);
        assert_eq!(fb.get(l.width - 1, l.height - 1), FRAME);
        assert_eq!(fb.get(1, 1), FACE);
        let r = l.icons[0];
        assert_eq!((r.w, r.h), (24, 24));
        assert_eq!(fb.get(r.x, r.y), 0xFFFF_0000);
        assert_eq!(fb.get(r.right() - 1, r.bottom() - 1), 0xFFFF_0000);
        assert_eq!(fb.get(r.right(), r.bottom()), FACE);
    }

    /// Under the pointer an icon's whole cell has the bar's box, as Windows 7 paints it at 150%
    /// (pixels from the capture of 2026-12-08: the side line, the glow at the bottom).
    #[test]
    fn the_cell_under_the_pointer_lights() {
        let l = layout(Dpi::P150, 1, false);
        let mut fb = Framebuffer::new(l.width, l.height, 0);
        paint(&mut fb, &l, &[None], &[(Press::Hot, 255)]);
        let c = l.cells[0];
        assert_eq!((c.w, c.h), (48, 48));
        let at = |x, y| fb.get(c.x + x, c.y + y);
        assert_eq!([at(0, 20), at(1, 20), at(10, 40), at(24, 46), at(24, 47)], [0xFFB7_B7B7, 0xFFF8_F8F8, FACE, 0xFFC7_E3FF, 0xFFC9_E3FF]);
    }
}
