//! Paint's pictures, as Windows 98's MSPAINT.EXE has them (kept in bevel-art, `art/src/paint.rs`):
//! the tool strip, the Magnifier's zoom levels, the opaque/transparent pair, the airbrush sprays,
//! and the two icons. This module only draws them.

use crate::fb::{Framebuffer, Icon};

const TOOLS: &[u8; 448 * 16 * 3] = crate::art::exactly("paint/tools", crate::art::ANY);
const ZOOM: &[u8; 92 * 9 * 3] = crate::art::exactly("paint/zoom", crate::art::ANY);
const OPAQUE: &[u8; 72 * 23 * 3] = crate::art::exactly("paint/opaque", crate::art::ANY);
const AIRBRUSH: &[u8; 72 * 24 * 3] = crate::art::exactly("paint/airbrush", crate::art::ANY);
const DOCUMENT: &[u8; (16 * 16 + 32 * 32) * 4] = crate::art::exactly("paint/document", crate::art::ANY);
const PROGRAM: &[u8; (16 * 16 + 32 * 32) * 4] = crate::art::exactly("paint/program", crate::art::ANY);
/// 95's own (`private/probes/paint/icons/win95-*`): the paint bucket, and the picture page of its caption.
const PROGRAM_95: &[u8; (16 * 16 + 32 * 32) * 4] = crate::art::exactly("paint/program-95", crate::art::ANY);
const DOCUMENT_95: &[u8; (16 * 16 + 32 * 32) * 4] = crate::art::exactly("paint/document-95", crate::art::ANY);

/// A strip of R G B pixels `width` wide.
struct Strip {
    rgb: &'static [u8],
    width: i32,
}

impl Strip {
    fn at(&self, x: i32, y: i32) -> u32 {
        let i = ((y * self.width + x) * 3) as usize;
        u32::from_be_bytes([0, self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]])
    }

    /// Draws the part (sx, sy, w, h) at (x, y): pixels of `key` are see-through; `map` may change
    /// a color (the chosen entry's white-on-navy pictures).
    #[allow(clippy::too_many_arguments)]
    fn draw(&self, fb: &mut Framebuffer, (sx, sy, w, h): (i32, i32, i32, i32), x: i32, y: i32, key: Option<u32>, map: impl Fn(u32) -> u32) {
        for dy in 0..h {
            for dx in 0..w {
                let c = self.at(sx + dx, sy + dy);
                if Some(c) != key {
                    fb.set(x + dx, y + dy, 0xFF00_0000 | map(c));
                }
            }
        }
    }
}

/// Tool `i`'s 16x16 picture (0..16 in the tool box's order) at (x, y); FF0000 is see-through.
pub fn tool(fb: &mut Framebuffer, i: usize, x: i32, y: i32) {
    Strip { rgb: TOOLS, width: 448 }.draw(fb, (16 * i as i32, 0, 16, 16), x, y, Some(0xFF0000), |c| c);
}

/// The Magnifier's picture of zoom level `i` (1x, 2x, 6x, 8x: 23 pixels each, 9 high) at (x, y);
/// chosen, its black is drawn white and its white navy (it lies on the navy band).
pub fn zoom(fb: &mut Framebuffer, i: usize, x: i32, y: i32, chosen: bool) {
    let w = [23, 23, 23, 23][i];
    Strip { rgb: ZOOM, width: 92 }.draw(fb, (23 * i as i32, 0, w, 9), x, y, None, |c| match (chosen, c) {
        (true, 0x000000) => 0xFFFFFF,
        (true, 0xFFFFFF) => 0x000080,
        (false, 0xFFFFFF) => 0xC0C0C0,
        _ => c,
    });
}

/// The opaque (0) or transparent (1) picture, 36x23, at (x, y); 800000 is see-through.
pub fn opaque(fb: &mut Framebuffer, i: usize, x: i32, y: i32) {
    Strip { rgb: OPAQUE, width: 72 }.draw(fb, (36 * i as i32, 0, 36, 23), x, y, Some(0x800000), |c| c);
}

/// Airbrush size `i`'s spray (small, medium, large), 24x24, at (x, y); chosen, its black is drawn
/// white on navy.
pub fn airbrush(fb: &mut Framebuffer, i: usize, x: i32, y: i32, chosen: bool) {
    Strip { rgb: AIRBRUSH, width: 72 }.draw(fb, (24 * i as i32, 0, 24, 24), x, y, Some(0xFFFFFF), |c| if chosen && c == 0 { 0xFFFFFF } else { c });
}

const FONTS_BAR: &[u8; 186 * 15 * 3] = crate::art::exactly("paint/fonts-bar", crate::art::ANY);

/// The text toolbar's button picture `i` (0 Bold, 1 Italic, 2 Underline: 98's bitmap 102, 16 x 15
/// each on the face color) at (x, y); grayed, its black is drawn etched as a disabled button's.
pub fn fonts_button(fb: &mut Framebuffer, i: usize, x: i32, y: i32, grayed: bool) {
    let s = Strip { rgb: FONTS_BAR, width: 186 };
    if grayed {
        s.draw(fb, (16 * i as i32, 0, 16, 15), x + 1, y + 1, Some(0xC0C0C0), |c| if c == 0 { 0xFFFFFF } else { c });
        s.draw(fb, (16 * i as i32, 0, 16, 15), x, y, Some(0xC0C0C0), |c| if c == 0 { 0x808080 } else { c });
    } else {
        s.draw(fb, (16 * i as i32, 0, 16, 15), x, y, Some(0xC0C0C0), |c| c);
    }
}

/// One of Paint's own pointers (`art/src/paint_cursors.rs`: the hot spot is the palette's one
/// entry, x * 256 + y).
const fn cursor(what: &str) -> crate::kit::CursorArt {
    let r = crate::art::rows(what, crate::art::ANY);
    // Empty without `generic-art`, when no Paint pointer is ever drawn (lot 8).
    let hot = if r.palette.is_empty() { 0 } else { r.palette[0].1 as i32 };
    crate::kit::CursorArt { rows: r.rows, hot: (hot / 256, hot % 256) }
}

/// The tools' pointers over the canvas (98's CURSOR resources; which is which: decisions.md,
/// "Paint", step 8).
pub static CURSOR_PENCIL: crate::kit::CursorArt = cursor("paint/cursor-pencil");
pub static CURSOR_BRUSH: crate::kit::CursorArt = cursor("paint/cursor-brush");
pub static CURSOR_AIRBRUSH: crate::kit::CursorArt = cursor("paint/cursor-airbrush");
pub static CURSOR_FILL: crate::kit::CursorArt = cursor("paint/cursor-fill");
pub static CURSOR_PICK: crate::kit::CursorArt = cursor("paint/cursor-pick");
pub static CURSOR_MAGNIFIER: crate::kit::CursorArt = cursor("paint/cursor-magnifier");
pub static CURSOR_CROSS: crate::kit::CursorArt = cursor("paint/cursor-cross");
pub static CURSOR_MOVE: crate::kit::CursorArt = cursor("paint/cursor-move");
/// The selection's handles: top-left/bottom-right, top-right/bottom-left, sides, top and bottom.
pub static CURSOR_SIZE_NWSE: crate::kit::CursorArt = cursor("paint/cursor-size-nwse");
pub static CURSOR_SIZE_NESW: crate::kit::CursorArt = cursor("paint/cursor-size-nesw");
pub static CURSOR_SIZE_WE: crate::kit::CursorArt = cursor("paint/cursor-size-we");
pub static CURSOR_SIZE_NS: crate::kit::CursorArt = cursor("paint/cursor-size-ns");

fn icon_from(data: &[u8], size: i32) -> Icon {
    const SMALL: usize = 16 * 16 * 4;
    let (width, rgba) = if size == 32 { (32, &data[SMALL..]) } else { (16, &data[..SMALL]) };
    let pixels = rgba.as_chunks::<4>().0.iter().map(|&[r, g, b, a]| u32::from_be_bytes([a, r, g, b])).collect();
    Icon { width, height: width, pixels }
}

/// The window's icon (its caption and taskbar button): 98's picture page, 16 or 32.
pub fn window_icon(size: i32) -> Icon {
    icon_from(DOCUMENT, size)
}

/// The program's own icon (its file, the Start menu, Quick Search): the pencil cup, 16 or 32.
pub fn icon(size: i32) -> Icon {
    icon_from(PROGRAM, size)
}

/// The caption's picture in the look `era` (95's own picture page; 98's elsewhere, 2000's the same).
pub fn window_icon_in(era: crate::theme::Era, size: i32) -> Icon {
    icon_from(if era == crate::theme::Era::Win95 { DOCUMENT_95 } else { DOCUMENT }, size)
}

/// The program's picture in the look `era` (95's paint bucket; 98's pencil cup elsewhere).
pub fn icon_in(era: crate::theme::Era, size: i32) -> Icon {
    icon_from(if era == crate::theme::Era::Win95 { PROGRAM_95 } else { PROGRAM }, size)
}
