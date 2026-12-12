//! Windows 7's volume flyout, which a click on the speaker in the notification area opens under the
//! 7 style: SndVol.exe's small window of the default device, its picture, its slider with the device's
//! meter beside it, its mute button, and "Mixer" under them.
//!
//! Measured on Windows 7 Ultimate SP1 in a virtual machine (2026-12-09) at 96, 120, 144, 168 and 192
//! DPI, in every state (the pointer on each part, pressed, muted, the volume at 0, 5..100), and at 96
//! DPI with tones of known loudness playing:
//!
//! - **The face**: white, `FACE_W` x `FACE_H` with the link band (`BAND_H` rows of it, the box of
//!   hidden icons' colours: `overflow::paint_band`), inside the flyouts' frame; placed as that box,
//!   centred on the speaker's picture, `overflow::aero_gap` above the bar.
//! - **The device's picture** (mmres.dll 3010, 8 q square: Windows 7 shrank 48 to 40 and enlarged
//!   48 to 56 and 64, nearest pixel) in its button (8 q + 7 by 8 q + 4, the picture 3 in and 2
//!   down); **the mute button** (8 q by 8 q - 2) holds SndVol.exe's speaker (110) or muted speaker
//!   (111), 4 q square, centred. Under the pointer a button's box fades in and out in four steps,
//!   as the bar's notification icons' (`seven_bar::tray_boxes`); pressed, its darker box at once
//!   and its picture one column right. The boxes are Windows 7's own, cut from its captures.
//! - **The slider**: TrackBar's channel (924, a nine-grid) in `CHANNEL`, the thumb (part 8: focused
//!   at rest, hot under the pointer and held, normal at half its strength when muted; 917, 918 and
//!   919 shrunk to `THUMB`'s size, the muted one a column wider and a row higher from 120 DPI; all
//!   within a unit of the captures) `travel` rows from the loudest to silence, rounded (the keys
//!   move it by 1% and 20%); beside it the wedge and ticks Windows 7 drew (cut from its captures).
//! - **The meter**, in the channel, while the device plays: from the bottom a green bar as high as
//!   the loudness after the volume (the device's peak times the volume), its green fading from
//!   CC to 9A down the bar; above it, up to the peak before the volume, the channel greyed
//!   (C3C5C5). Both are the channel's inner rows times the share, rounded (exact on six captures).
//! - **"Mixer"**: Segoe UI 9 pt in the link colour, its ink centred (rounded right) and
//!   `MIXER_INK` rows down the band; under the pointer underlined `UNDERLINE` rows down the band.
//!
//! Opening and closing: at once (films at 96 DPI). PROVISIONAL: the Basic flyout (the box of hidden
//! icons' one-pixel frame, no capture), the meter's colours at 120..192 DPI (measured at 96).

use super::{Dpi, Press, flyout, overflow};
use crate::art::{Look, Pic};
use crate::fb::{Framebuffer, Icon, Rect};

/// The face's width and height (with the band), the band's rows, at 96..192 DPI.
const FACE_W: [i32; 5] = [68, 78, 98, 117, 127];
const FACE_H: [i32; 5] = [289, 385, 481, 578, 616];
const BAND_H: [i32; 5] = [43, 53, 65, 75, 86];
/// The device's and mute buttons' top-left corners in the face.
const DEVICE_AT: [(i32, i32); 5] = [(14, 12), (16, 16), (20, 20), (24, 24), (26, 25)];
const MUTE_AT: [(i32, i32); 5] = [(18, 198), (20, 264), (25, 329), (30, 395), (33, 421)];
/// The slider's channel (x, y, w, h) and thumb (x, top at the loudest, w, h, rows to silence).
const CHANNEL: [(i32, i32, i32, i32); 5] = [(23, 68, 6, 117), (29, 90, 7, 158), (34, 111, 9, 200), (39, 131, 10, 245), (39, 139, 12, 262)];
const THUMB: [(i32, i32, i32, i32, i32); 5] =
    [(21, 64, 19, 11, 114), (24, 86, 24, 12, 153), (31, 106, 26, 14, 195), (36, 125, 26, 14, 242), (39, 132, 26, 14, 261)];
/// The wedge and ticks beside the channel (x, y, w, h).
const WEDGE: [(i32, i32, i32, i32); 5] = [(29, 64, 17, 125), (36, 86, 16, 165), (43, 106, 23, 209), (49, 126, 29, 255), (51, 134, 33, 273)];
/// "Mixer": its ink's first row, and the underline's row, down the band.
const MIXER_INK: [i32; 5] = [17, 21, 27, 30, 36];
const UNDERLINE: [i32; 5] = [27, 33, 42, 48, 55];
pub const MIXER: &str = "Mixer";

/// The channel's colours (TrackBar's 924): its corners, sides and inside.
const CHANNEL_TOP: [u32; 3] = [0xFF9B_9C9C, 0xFFB0_B0B0, 0xFFEE_EFEF];
const CHANNEL_MIDDLE: [u32; 3] = [0xFFB0_B0B0, 0xFFE7_EAEA, 0xFFFD_FDFD];
const CHANNEL_BOTTOM: [u32; 3] = [0xFFEE_EFEF, 0xFFFC_FCFC, 0xFFFD_FDFD];
/// The meter: the greyed rows' left, middle and right columns; the green bar's top and bottom
/// green; its bottom row (on the channel's bottom row).
const GREYED: [u32; 3] = [0xFFD5_D7D7, 0xFFC3_C5C5, 0xFFE6_E6E6];
const GREEN_TOP: i32 = 0xCC;
const GREEN_BOTTOM: i32 = 0x9A;
const GREEN_FOOT: [u32; 3] = [0xFFC1_DAC1, 0xFF8C_BF8C, 0xFFC2_DBC2];

/// The thumbs, premultiplied: focused, hot, then muted (a column wider and a row higher from 120 DPI).
const THUMBS: [Pic; 3] = [
    crate::art::pic_exactly::<{ 19 * 33 * 4 }>("seven/vol-thumb-96-pm", Look::Win7),
    crate::art::pic_exactly::<{ 25 * 37 * 4 }>("seven/vol-thumb-120-pm", Look::Win7),
    crate::art::pic_exactly::<{ 27 * 43 * 4 }>("seven/vol-thumb-144-pm", Look::Win7),
];
const WEDGES: [Pic; 5] = [
    crate::art::pic_exactly::<{ 17 * 125 * 4 }>("seven/vol-wedge-96", Look::Win7),
    crate::art::pic_exactly::<{ 16 * 165 * 4 }>("seven/vol-wedge-120", Look::Win7),
    crate::art::pic_exactly::<{ 23 * 209 * 4 }>("seven/vol-wedge-144", Look::Win7),
    crate::art::pic_exactly::<{ 29 * 255 * 4 }>("seven/vol-wedge-168", Look::Win7),
    crate::art::pic_exactly::<{ 33 * 273 * 4 }>("seven/vol-wedge-192", Look::Win7),
];
const DEVICE: [Pic; 5] = [
    crate::art::pic_exactly::<{ 32 * 32 * 4 }>("seven/vol-device-32", Look::Win7),
    crate::art::pic_exactly::<{ 40 * 40 * 4 }>("seven/vol-device-40", Look::Win7),
    crate::art::pic_exactly::<{ 48 * 48 * 4 }>("seven/vol-device-48", Look::Win7),
    crate::art::pic_exactly::<{ 56 * 56 * 4 }>("seven/vol-device-56", Look::Win7),
    crate::art::pic_exactly::<{ 64 * 64 * 4 }>("seven/vol-device-64", Look::Win7),
];
const SPEAKER: [Pic; 5] = [
    crate::art::pic_exactly::<{ 16 * 16 * 4 }>("seven/vol-speaker-16", Look::Win7),
    crate::art::pic_exactly::<{ 20 * 20 * 4 }>("seven/vol-speaker-20", Look::Win7),
    crate::art::pic_exactly::<{ 24 * 24 * 4 }>("seven/vol-speaker-24", Look::Win7),
    crate::art::pic_exactly::<{ 28 * 28 * 4 }>("seven/vol-speaker-28", Look::Win7),
    crate::art::pic_exactly::<{ 32 * 32 * 4 }>("seven/vol-speaker-32", Look::Win7),
];
const MUTED: [Pic; 5] = [
    crate::art::pic_exactly::<{ 16 * 16 * 4 }>("seven/vol-muted-16", Look::Win7),
    crate::art::pic_exactly::<{ 20 * 20 * 4 }>("seven/vol-muted-20", Look::Win7),
    crate::art::pic_exactly::<{ 24 * 24 * 4 }>("seven/vol-muted-24", Look::Win7),
    crate::art::pic_exactly::<{ 28 * 28 * 4 }>("seven/vol-muted-28", Look::Win7),
    crate::art::pic_exactly::<{ 32 * 32 * 4 }>("seven/vol-muted-32", Look::Win7),
];
/// The buttons' boxes, hot above pressed.
const DEVICE_BOX: [Pic; 5] = [
    crate::art::pic_exactly::<{ 39 * 72 * 4 }>("seven/vol-device-box-96", Look::Win7),
    crate::art::pic_exactly::<{ 47 * 88 * 4 }>("seven/vol-device-box-120", Look::Win7),
    crate::art::pic_exactly::<{ 55 * 104 * 4 }>("seven/vol-device-box-144", Look::Win7),
    crate::art::pic_exactly::<{ 63 * 120 * 4 }>("seven/vol-device-box-168", Look::Win7),
    crate::art::pic_exactly::<{ 71 * 136 * 4 }>("seven/vol-device-box-192", Look::Win7),
];
const MUTE_BOX: [Pic; 5] = [
    crate::art::pic_exactly::<{ 32 * 60 * 4 }>("seven/vol-mute-box-96", Look::Win7),
    crate::art::pic_exactly::<{ 40 * 76 * 4 }>("seven/vol-mute-box-120", Look::Win7),
    crate::art::pic_exactly::<{ 48 * 92 * 4 }>("seven/vol-mute-box-144", Look::Win7),
    crate::art::pic_exactly::<{ 56 * 108 * 4 }>("seven/vol-mute-box-168", Look::Win7),
    crate::art::pic_exactly::<{ 64 * 124 * 4 }>("seven/vol-mute-box-192", Look::Win7),
];

/// The flyout's parts a pointer reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Device,
    Thumb,
    /// The slider above or below the thumb (a click there moves a page).
    Above,
    Below,
    Mute,
    Mixer,
}

/// Where everything of the flyout goes, from its window's top-left corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeLayout {
    pub dpi: Dpi,
    pub width: i32,
    pub height: i32,
    /// The frame round the face: `flyout::border` under Aero, 1 under Basic.
    pub edge: i32,
    pub band: Rect,
    pub device: Rect,
    pub mute: Rect,
    pub channel: Rect,
    /// The thumb's column, its top at the loudest, its size, and its rows to silence.
    pub thumb: Rect,
    pub travel: i32,
    pub wedge: Rect,
    /// "Mixer"'s words (where a click opens the mixer), where its letters are drawn from, and its
    /// underline's row.
    pub mixer: Rect,
    pub mixer_at: (i32, i32),
    pub underline_y: i32,
}

/// The tables' column for `dpi` (the five measured scales; the flyout is drawn at one of them).
fn col(dpi: Dpi) -> usize {
    (dpi.quarters() - 4).clamp(0, 4) as usize
}

/// The flyout at `dpi`, inside a frame of `edge` pixels each side.
pub fn layout(dpi: Dpi, edge: i32) -> VolumeLayout {
    let i = col(dpi);
    let q = dpi.quarters();
    let (fw, fh) = (FACE_W[i], FACE_H[i]);
    let at = |(x, y): (i32, i32), w: i32, h: i32| Rect::new(edge + x, edge + y, w, h);
    let (cx, cy, cw, ch) = CHANNEL[i];
    let (tx, ty, tw, th, travel) = THUMB[i];
    let band = Rect::new(edge, edge + fh - BAND_H[i], fw, BAND_H[i]);
    let font = dpi.letters(false);
    let (dx, dy) = overflow::ink_offset(font, MIXER);
    let ink_w = ink_width(font, MIXER);
    let mixer_at = (edge + (fw - ink_w + 1) / 2 - dx, band.y + MIXER_INK[i] - dy);
    VolumeLayout {
        dpi,
        width: fw + 2 * edge,
        height: fh + 2 * edge,
        edge,
        band,
        device: at(DEVICE_AT[i], 8 * q + 7, 8 * q + 4),
        mute: at(MUTE_AT[i], 8 * q, 8 * q - 2),
        channel: at((cx, cy), cw, ch),
        thumb: at((tx, ty), tw, th),
        travel,
        wedge: at((WEDGE[i].0, WEDGE[i].1), WEDGE[i].2, WEDGE[i].3),
        mixer: Rect::new(mixer_at.0, mixer_at.1, font.measure(MIXER), font.height),
        mixer_at,
        underline_y: band.y + UNDERLINE[i],
    }
}

/// The columns `text`'s ink covers.
fn ink_width(font: &crate::text::Font, text: &str) -> i32 {
    let mut fb = Framebuffer::new(font.measure(text) + 4, font.height + 4, 0);
    font.draw(&mut fb, 0, 0, text, overflow::LINK);
    let ink: Vec<i32> = (0..fb.width).filter(|&x| (0..fb.height).any(|y| fb.get(x, y) != 0)).collect();
    ink.last().map_or(0, |last| last - ink[0] + 1)
}

/// The thumb at `level`: `travel` rows from the loudest to silence, rounded (the slider follows the
/// volume finer than its keyboard's steps: 40.1% at 168 DPI stood a row above 40%).
pub fn thumb_at(l: &VolumeLayout, level: f32) -> Rect {
    let down = ((1.0 - level.clamp(0.0, 1.0)) * l.travel as f32).round() as i32;
    Rect::new(l.thumb.x, l.thumb.y + down, l.thumb.w, l.thumb.h)
}

/// The volume for the thumb's top at row `top`.
pub fn level_at(l: &VolumeLayout, top: i32) -> f32 {
    (1.0 - (top - l.thumb.y) as f32 / l.travel as f32).clamp(0.0, 1.0)
}

/// The part under the point (x, y) of the window, the volume at `level`.
pub fn part_at(l: &VolumeLayout, level: f32, x: i32, y: i32) -> Option<Part> {
    let thumb = thumb_at(l, level);
    let slider = Rect::new(l.thumb.x, l.thumb.y, l.thumb.w, l.travel + l.thumb.h);
    if l.device.contains(x, y) {
        Some(Part::Device)
    } else if l.mute.contains(x, y) {
        Some(Part::Mute)
    } else if thumb.contains(x, y) {
        Some(Part::Thumb)
    } else if slider.contains(x, y) {
        Some(if y < thumb.y { Part::Above } else { Part::Below })
    } else if l.mixer.contains(x, y) {
        Some(Part::Mixer)
    } else {
        None
    }
}

/// What the flyout shows: the volume, the mute, the device's peak before the volume (0 when it
/// plays nothing), the buttons' boxes (as `seven_bar::tray_boxes`: device, mute), whether the
/// pointer is on the thumb (or holds it) and on "Mixer".
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct State {
    pub level: f32,
    pub muted: bool,
    pub peak: f32,
    pub device: (Press, u8),
    pub mute: (Press, u8),
    pub thumb_hot: bool,
    pub mixer_hot: bool,
}

/// A pixel of a straight-alpha picture `w` wide.
fn straight(pic: &[u8], w: i32, x: i32, y: i32) -> u32 {
    let i = ((y * w + x) * 4) as usize;
    u32::from_be_bytes([pic[i + 3], pic[i], pic[i + 1], pic[i + 2]])
}

/// Lays a button's box (`pic`, `r`'s size, hot above pressed) over the white face, `lit` of 255 of
/// it (normal: nothing).
fn lay_box(fb: &mut Framebuffer, pic: &[u8], r: Rect, (press, lit): (Press, u8)) {
    let row0 = match press {
        Press::Normal => return,
        Press::Hot => 0,
        Press::Pressed => r.h,
    };
    for y in 0..r.h {
        for x in 0..r.w {
            fb.set(r.x + x, r.y + y, super::mix(overflow::FACE, straight(pic, r.w, x, row0 + y), lit));
        }
    }
}

/// The meter in the channel `ch`: the greyed rows up to the peak, the green bar up to the peak
/// times the volume (none when muted).
fn paint_meter(fb: &mut Framebuffer, ch: Rect, s: &State) {
    if s.peak <= 0.0 {
        return;
    }
    let inner = ch.h - 2;
    let last = ch.bottom() - 2;
    let rows = |v: f32| (v.clamp(0.0, 1.0) * inner as f32).round() as i32;
    let pre = rows(s.peak);
    let post = if s.muted { 0 } else { rows(s.peak * s.level).min(pre) };
    let (left, right) = (ch.x + 1, ch.right() - 1);
    let pick = |x: i32, c: [u32; 3]| if x == left { c[0] } else if x == right { c[2] } else { c[1] };
    for y in last - pre + 1..=last - post {
        for x in left..=right {
            fb.set(x, y, pick(x, GREYED));
        }
    }
    for k in 0..post {
        let g = GREEN_TOP - ((GREEN_TOP - GREEN_BOTTOM) * k * 2 + (post - 1).max(1)) / (2 * (post - 1).max(1));
        let g = if post == 1 { GREEN_BOTTOM } else { g } as u32;
        let green = [0xFF84_0085 | g << 8, 0xFF33_0033 | g << 8, 0xFF8D_008D | ((g + 231) / 2) << 8];
        for x in left..=right {
            fb.set(x, last - post + 1 + k, pick(x, green));
        }
    }
    if post > 0 {
        for x in left..=right {
            fb.set(x, ch.bottom() - 1, pick(x, GREEN_FOOT));
        }
    }
}

/// Paints the face and what is on it into `fb` at the layout's place (the Basic frame round it when
/// the edge is 1).
pub fn paint(fb: &mut Framebuffer, l: &VolumeLayout, s: &State) {
    let i = col(l.dpi);
    let q = l.dpi.quarters();
    let e = l.edge;
    fb.fill(Rect::new(e, e, l.width - 2 * e, l.height - 2 * e), overflow::FACE);
    overflow::paint_band(fb, l.band);
    // The wedge and ticks, the channel, the meter in it.
    let wedge = WEDGES[i].bytes();
    for y in 0..l.wedge.h {
        for x in 0..l.wedge.w {
            fb.set(l.wedge.x + x, l.wedge.y + y, straight(wedge, l.wedge.w, x, y));
        }
    }
    let ch = l.channel;
    for y in 0..ch.h {
        let row = if y == 0 { CHANNEL_TOP } else if y == ch.h - 1 { CHANNEL_BOTTOM } else { CHANNEL_MIDDLE };
        for x in 0..ch.w {
            fb.set(ch.x + x, ch.y + y, row[if x == 0 { 0 } else if x == ch.w - 1 { 2 } else { 1 }]);
        }
    }
    paint_meter(fb, ch, s);
    // The thumb: focused, hot, or normal at half its strength when muted.
    let thumb = thumb_at(l, s.level);
    let pic = THUMBS[i.min(2)].bytes();
    let more = i32::from(i > 0);
    let (row0, strength, grow) = match (s.muted, s.thumb_hot) {
        (true, _) => (2 * thumb.h, 128, more),
        (false, true) => (thumb.h, 255, 0),
        (false, false) => (0, 255, 0),
    };
    for y in 0..thumb.h + grow {
        for x in 0..thumb.w + grow {
            let p = super::px(pic, thumb.w + more, x, row0 + y);
            fb.over_premultiplied(thumb.x + x, thumb.y + y, if strength == 255 { p } else { super::mix(0, p, strength) });
        }
    }
    // The buttons, their pictures (one column right when pressed).
    let (device, speaker) = (8 * q, 4 * q);
    lay_box(fb, DEVICE_BOX[i].bytes(), l.device, s.device);
    let shift = |b: (Press, u8)| i32::from(b.0 == Press::Pressed);
    fb.draw_icon(&crate::luna::icon_of(DEVICE[i].bytes(), device), l.device.x + 3 + shift(s.device), l.device.y + 2);
    lay_box(fb, MUTE_BOX[i].bytes(), l.mute, s.mute);
    let pic = if s.muted { MUTED[i].bytes() } else { SPEAKER[i].bytes() };
    fb.draw_icon(&crate::luna::icon_of(pic, speaker), l.mute.x + 2 * q + shift(s.mute), l.mute.y + 2 * q - 1);
    // "Mixer", underlined under the pointer.
    l.dpi.letters(false).draw(fb, l.mixer_at.0, l.mixer_at.1, MIXER, overflow::LINK);
    if s.mixer_hot {
        fb.fill(Rect::new(l.mixer.x, l.underline_y, l.mixer.w, 1), overflow::LINK);
    }
    if e == 1 {
        fb.frame(Rect::new(0, 0, l.width, l.height), overflow::FRAME, overflow::FRAME);
    }
}

/// Paints the Aero flyout into `fb`, the window's picture with DWM's shadow round it
/// (`flyout::SHADOW` wider and higher than the layout): DWM's frame over `glass`, the window's
/// glass without its reflection, for a window at `at` on its screen of `screen` pixels.
pub fn paint_aero(fb: &mut Framebuffer, l: &VolumeLayout, glass: &Framebuffer, at: (i32, i32), screen: (i32, i32), s: &State) {
    let [left, top, ..] = flyout::SHADOW;
    flyout::paint(fb, l.dpi, left, top, l.width, l.height, glass, at, screen);
    let mut window = Framebuffer::new(l.width, l.height, 0);
    paint(&mut window, l, s);
    let e = l.edge;
    fb.blit_part(&window, Rect::new(e, e, l.width - 2 * e, l.height - 2 * e), left + e, top + e);
}

/// The device's picture at the flyout's size (for a check of the pictures' sizes).
pub fn device_picture(dpi: Dpi) -> Icon {
    crate::luna::icon_of(DEVICE[col(dpi)].bytes(), 8 * dpi.quarters())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DPIS: [Dpi; 5] = [Dpi::P100, Dpi::P125, Dpi::P150, Dpi::P175, Dpi::P200];

    /// The faces Windows 7 drew at the five scales (inside DWM's frame): their size, their band,
    /// their buttons and slider where its captures have them.
    #[test]
    fn the_flyout_is_laid_out_as_windows_7s() {
        let faces = [(68, 289, 246), (78, 385, 332), (98, 481, 416), (117, 578, 503), (127, 616, 530)];
        for (dpi, (w, h, band)) in DPIS.into_iter().zip(faces) {
            let e = flyout::border(dpi);
            let l = layout(dpi, e);
            assert_eq!((l.width - 2 * e, l.height - 2 * e, l.band.y - e), (w, h, band), "{dpi:?}");
            assert_eq!(device_picture(dpi).width, 8 * dpi.quarters());
        }
        let l = layout(Dpi::P100, 8);
        assert_eq!(l.device, Rect::new(8 + 14, 8 + 12, 39, 36));
        assert_eq!(l.mute, Rect::new(8 + 18, 8 + 198, 32, 30));
        assert_eq!(l.wedge, Rect::new(8 + 29, 8 + 64, 17, 125));
        let l = layout(Dpi::P200, 13);
        assert_eq!(l.mute, Rect::new(13 + 33, 13 + 421, 64, 62));
        assert_eq!(l.wedge, Rect::new(13 + 51, 13 + 134, 33, 273));
    }

    /// The thumb's top at the volumes Windows 7's captures show (96 DPI: 100, 80, 60, 40, 20, 5, 0
    /// at rows 64, 87, 110, 132, 155, 172, 178 of the face), and back from a row to the volume.
    #[test]
    fn the_thumb_stands_where_windows_7_put_it() {
        let l = layout(Dpi::P100, 0);
        let tops: Vec<i32> = [1.0, 0.8, 0.6, 0.4, 0.2, 0.05, 0.0].iter().map(|&v| thumb_at(&l, v).y).collect();
        assert_eq!(tops, [64, 87, 110, 132, 155, 172, 178]);
        for top in 64..=178 {
            assert_eq!(thumb_at(&l, level_at(&l, top)).y, top);
        }
        assert_eq!(part_at(&l, 0.6, 30, 115), Some(Part::Thumb));
        assert_eq!(part_at(&l, 0.6, 30, 90), Some(Part::Above));
        assert_eq!(part_at(&l, 0.6, 30, 150), Some(Part::Below));
        assert_eq!(part_at(&l, 0.6, 30, 30), Some(Part::Device));
        assert_eq!(part_at(&l, 0.6, 30, 210), Some(Part::Mute));
        assert_eq!(part_at(&l, 0.6, 2, 2), None);
        let m = l.mixer;
        assert_eq!(part_at(&l, 0.6, m.x + m.w / 2, m.y + m.h / 2), Some(Part::Mixer));
    }

    /// The meter as Windows 7 drew it at 96 DPI, a tone at half loudness playing: at full volume
    /// green from row 127 of the face down; at 60% greyed rows 127..149, green from row 150.
    #[test]
    fn the_meter_shows_the_peak_and_the_volume() {
        let l = layout(Dpi::P100, 0);
        let at = |s: State, y: i32| {
            let mut fb = Framebuffer::new(l.width, l.height, 0);
            paint(&mut fb, &l, &s);
            fb.get(25, y) & 0xFF_FFFF
        };
        let half = State { peak: 0.49998, level: 1.0, ..State::default() };
        assert_eq!([at(half, 126), at(half, 127), at(half, 183)], [0xE7EAEA, 0x33CC33, 0x339A33]);
        let s = State { level: 0.6, ..half };
        assert_eq!([at(s, 126), at(s, 127), at(s, 149), at(s, 150)], [0xE7EAEA, 0xC3C5C5, 0xC3C5C5, 0x33CC33]);
        // Silent: the channel as at rest; muted: greyed up to the peak, no green.
        assert_eq!(at(State { level: 1.0, ..State::default() }, 183), 0xE7EAEA);
        assert_eq!(at(State { muted: true, ..s }, 183), 0xC3C5C5);
    }

    /// Pixels of Windows 7's flyout at 96 DPI (the contributor's VM's capture, the volume at 0): the channel's
    /// side, the wedge, the thumb's rim and face, the band, the device's picture.
    #[test]
    fn the_face_wears_windows_7s_pixels() {
        let l = layout(Dpi::P100, 0);
        let mut fb = Framebuffer::new(l.width, l.height, 0);
        paint(&mut fb, &l, &State::default());
        let at = |x: i32, y: i32| fb.get(x, y) & 0xFF_FFFF;
        assert_eq!([at(23, 100), at(24, 100), at(28, 100), at(29, 100), at(30, 100)], [0xB0B0B0, 0xE7EAEA, 0xFDFDFD, 0xEAEFF2, 0xD5DFE5]);
        assert_eq!([at(23, 178), at(25, 183), at(30, 183)], [0x3C7FB1, 0xBDE6FD, 0xBDE6FD]);
        assert_eq!([at(20, 20), at(30, 30), at(34, 212)], [0x72828F, 0x606061, 0x8CBAEA], "the device's and speaker's pictures");
        assert_eq!([at(3, 246), at(3, 251), at(3, 288)], [0xCCD9EA, 0xF1F5FB, 0xF1F5FB]);
        assert_eq!(at(0, 0), 0xFFFFFF);
    }
}
