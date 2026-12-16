//! The XP desktop (a first version, 2026-11-29): Bliss stretched over the whole screen and the
//! desktop's icons with XP's soft 32-bit pictures and shadowed labels, under the Windows XP style.
//! Measured on the owner's XP Reference PC (`private/probes/xp-desktop/notes.md`; theme-spec.md,
//! "The XP desktop").
//!
//! Unlike the classic desktops, which are painted at 1x and enlarged as a whole, the XP desktop is
//! painted straight at the screen's own pixels (`paint`): the wallpaper stretched smoothly to them
//! (`stretch`), the pictures at their final size (`icon_at`), and only the 1x things (the labels
//! with their shadows, the selection boxes, the rename box) drawn at 1x and enlarged as the XP
//! style's letters are. At size 1 every part is XP's own rule.

use crate::art::{Look, Pic};
use crate::desktop_icons::{Desktop, Picture as Shown, System};
use crate::display::Picture;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::scale::{Scale, Way};
use crate::text::Font;
use crate::theme::{Era, Theme};

/// The selected label's box and the colour a selected picture is tinted with (316AC5, measured).
const SELECTED: u32 = 0xFF31_6AC5;
/// One line of a label (Tahoma 8's line pitch).
const LINE_H: i32 = 13;
/// A dragged icon's share over what is under it (the 2000 look's way: PROVISIONAL).
const DRAG_ALPHA: u32 = 120;

/// XP's desktop colour behind the wallpaper (`Control Panel\Colors` Background "0 78 152"; a
/// desktop with the wallpaper (None) showed it in every pixel).
pub const DESKTOP: u32 = 0xFF00_4E98;

/// The disc's bliss.jpg (`art` key `xp/bliss`).
const BLISS_FILE: crate::art::Pic = crate::art::pic("xp/bliss", crate::art::Look::WinXp);

/// XP's own picture the XP desktop's wallpaper is drawn from for a screen of `w` x `h` pixels:
/// Bliss's 800x600, kept decoded (1.9 MB). The owner's larger master (`bliss_master`) is chosen in
/// `ground` (`uses_master`) and decoded only while a ground is made, not kept here (33 MB).
pub fn wallpaper_source(_w: i32, _h: i32) -> Option<std::sync::Arc<Picture>> {
    thread_local! {
        static BLISS: std::cell::RefCell<Option<std::sync::Arc<Picture>>> = const { std::cell::RefCell::new(None) };
    }
    BLISS.with(|b| {
        let mut b = b.borrow_mut();
        if b.is_none() {
            *b = crate::jpeg::decode(&BLISS_FILE).map(std::sync::Arc::new);
        }
        b.clone()
    })
}

/// `src` stretched to `w` x `h` as XP's Stretch did (notes.md, "XP's Stretch": bilinear with the
/// edges aligned, u = x (sw - 1) / (w - 1), the horizontal pass rounded, the vertical one cut down,
/// then one level less; the shape never kept). Exact rationals, no floating point. On the owner's
/// XP it leaves about a third of the pixels one level off (at most 2): XP's own integer steps
/// drift by up to 0.015 pixels and are not known.
pub fn stretch(src: &Picture, w: i32, h: i32) -> Framebuffer {
    let mut out = Framebuffer::new(w.max(0), h.max(0), DESKTOP);
    let (sw, sh) = (src.width, src.height);
    if sw <= 0 || sh <= 0 || w <= 0 || h <= 0 {
        return out;
    }
    if (w, h) == (sw, sh) {
        // A screen of the picture's own size shows it as it is (the owner's 800x600 XP: every
        // pixel Bliss's own, not one level darker).
        out.pixels.copy_from_slice(&src.pixels);
        return out;
    }
    // Each output column's two source columns and the second one's weight, r / d.
    let steps = |n: i32, s: i32| -> (Vec<(usize, usize, i64)>, i64) {
        let d = i64::from((n - 1).max(1));
        let v = (0..n)
            .map(|x| {
                let t = i64::from(x) * i64::from(s - 1);
                let i = (t / d) as i32;
                (i as usize, (i + 1).min(s - 1) as usize, t % d)
            })
            .collect();
        (v, d)
    };
    let (cols, d) = steps(w, sw);
    let (rows, e) = steps(h, sh);
    let ch = |p: u32, k: u32| i64::from((p >> k) & 0xFF);
    // The horizontal pass of one source row, rounded (kept for the two rows in use).
    let pass = |j: usize| -> Vec<[i64; 3]> {
        let row = &src.pixels[j * sw as usize..(j + 1) * sw as usize];
        cols.iter()
            .map(|&(i, i1, r)| {
                let (a, b) = (row[i], row[i1]);
                [16, 8, 0].map(|k| (2 * (ch(a, k) * (d - r) + ch(b, k) * r) + d) / (2 * d))
            })
            .collect()
    };
    let mut cache: [(usize, Vec<[i64; 3]>); 2] = [(usize::MAX, Vec::new()), (usize::MAX, Vec::new())];
    let row_of = |j: usize, cache: &mut [(usize, Vec<[i64; 3]>); 2]| -> Vec<[i64; 3]> {
        if let Some(c) = cache.iter().find(|c| c.0 == j) {
            return c.1.clone();
        }
        let v = pass(j);
        cache.swap(0, 1);
        cache[1] = (j, v.clone());
        v
    };
    for (y, &(j, j1, s)) in rows.iter().enumerate() {
        let (top, bottom) = (row_of(j, &mut cache), row_of(j1, &mut cache));
        let line = &mut out.pixels[y * w as usize..(y + 1) * w as usize];
        for (x, p) in line.iter_mut().enumerate() {
            let v = |k: usize| ((top[x][k] * (e - s) + bottom[x][k] * s) / e - 1).clamp(0, 255) as u32;
            *p = 0xFF00_0000 | v(0) << 16 | v(1) << 8 | v(2);
        }
    }
    out
}

/// The owner's larger Bliss (`art` `xp/bliss-4k`: the owner's own enlargement and crop, 3840x2160).
const BLISS_MASTER_FILE: crate::art::Pic = crate::art::pic("xp/bliss-4k", crate::art::Look::WinXp);

/// The owner's larger Bliss decoded (33 MB: decoded only while a ground is made, then let go).
pub fn bliss_master() -> Option<Picture> {
    crate::jpeg::decode(&BLISS_MASTER_FILE)
}

/// Whether a screen of `w` x `h` real pixels shows the owner's larger master (the coordinator's
/// rule, PROVISIONAL): with `xp_drawn = upscaled` whenever the screen is larger than 800x600; on a
/// screen of exactly 800x600, and always with `xp_drawn = exact`, XP's own picture by XP's stretch.
pub fn uses_master(w: i32, h: i32, upscaled: bool) -> bool {
    upscaled && (w > 800 || h > 600)
}

/// `src` scaled to FILL `w` x `h` keeping its shape (centred, what overflows cut): averaged by area
/// where it shrinks, bilinear where it grows (pixel centres), each way by itself across and down.
pub fn fill(src: &Picture, w: i32, h: i32) -> Framebuffer {
    let mut out = Framebuffer::new(w.max(0), h.max(0), DESKTOP);
    let (sw, sh) = (f64::from(src.width), f64::from(src.height));
    if src.width <= 0 || src.height <= 0 || w <= 0 || h <= 0 {
        return out;
    }
    let k = (f64::from(w) / sw).max(f64::from(h) / sh);
    // The part of the source shown: centred.
    let (cw, ch) = (f64::from(w) / k, f64::from(h) / k);
    let (cx, cy) = ((sw - cw) / 2.0, (sh - ch) / 2.0);
    // Each output index's source indices and weights (n outputs over [start, start + len) of a
    // source `s` long).
    let weights = |n: i32, start: f64, len: f64, s: i32| -> Vec<Vec<(usize, f32)>> {
        let step = len / f64::from(n);
        (0..n)
            .map(|i| {
                let mut v = Vec::new();
                if step > 1.0 {
                    // Shrinking: the area the output pixel covers.
                    let (a, b) = (start + f64::from(i) * step, start + f64::from(i + 1) * step);
                    let mut j = a.floor();
                    while j < b {
                        let cover = (j + 1.0).min(b) - j.max(a);
                        if cover > 0.0 {
                            v.push(((j as i32).clamp(0, s - 1) as usize, (cover / step) as f32));
                        }
                        j += 1.0;
                    }
                } else {
                    // Growing: bilinear between the two nearest source centres.
                    let c = start + (f64::from(i) + 0.5) * step - 0.5;
                    let j = c.floor();
                    let t = (c - j) as f32;
                    let clamp = |x: f64| (x as i32).clamp(0, s - 1) as usize;
                    v.push((clamp(j), 1.0 - t));
                    v.push((clamp(j + 1.0), t));
                }
                v
            })
            .collect()
    };
    let across = weights(w, cx, cw, src.width);
    let down = weights(h, cy, ch, src.height);
    let swu = src.width as usize;
    let mut row = vec![[0f32; 3]; swu];
    for (y, ws) in down.iter().enumerate() {
        row.iter_mut().for_each(|p| *p = [0.0; 3]);
        for &(j, wt) in ws {
            for (p, &s) in row.iter_mut().zip(&src.pixels[j * swu..(j + 1) * swu]) {
                for (c, k) in [16, 8, 0].into_iter().enumerate() {
                    p[c] += wt * ((s >> k) & 0xFF) as f32;
                }
            }
        }
        let line = &mut out.pixels[y * w as usize..(y + 1) * w as usize];
        for (o, ws) in line.iter_mut().zip(&across) {
            let mut acc = [0f32; 3];
            for &(i, wt) in ws {
                for c in 0..3 {
                    acc[c] += wt * row[i][c];
                }
            }
            let v = |c: usize| (acc[c].round().clamp(0.0, 255.0)) as u32;
            *o = 0xFF00_0000 | v(0) << 16 | v(1) << 8 | v(2);
        }
    }
    out
}

/// The XP desktop's ground over its whole area (`w` x `h` screen pixels holding `screens`, the
/// main one first; none: the whole area is one): the desktop colour, and Bliss over each screen by
/// itself, its bar's rows included: XP's own picture stretched as XP stretched it, or (`upscaled`,
/// a screen larger than 800x600: `uses_master`) the owner's larger master filling the screen. The
/// master is decoded once for the whole ground and let go when it is made: what stays is the ground
/// itself (the screens' pixels, as before).
pub fn ground(w: i32, h: i32, screens: &[Rect], upscaled: bool) -> Framebuffer {
    let mut fb = Framebuffer::new(w.max(0), h.max(0), DESKTOP);
    let whole = [Rect::new(0, 0, w.max(0), h.max(0))];
    let screens = if screens.is_empty() { &whole[..] } else { screens };
    let master = screens.iter().any(|s| uses_master(s.w, s.h, upscaled)).then(bliss_master).flatten();
    for s in screens {
        match &master {
            Some(m) if uses_master(s.w, s.h, upscaled) => fb.blit(&fill(m, s.w, s.h), s.x, s.y),
            _ => {
                if let Some(src) = wallpaper_source(s.w, s.h) {
                    fb.blit(&stretch(&src, s.w, s.h), s.x, s.y);
                }
            }
        }
    }
    fb
}

/// The XP desktop's ground for what XP's Display Properties chose (`choice`: (None), Bliss or the
/// person's own picture, `read` once it has been read; Stretch, Center or Tile): the desktop colour
/// alone for (None) and while a picture is not there yet; Bliss stretched as `ground` does; any
/// other picture stretched by XP's own rule (`stretch`) over each screen, centred on each screen at
/// its own pixels (cut equally when larger), or tiled from the main screen's top-left corner over
/// every screen. Bliss centred or tiled is XP's 800x600 picture. At the screen's own pixels, as XP
/// drew them.
pub fn ground_for(w: i32, h: i32, screens: &[Rect], upscaled: bool, choice: &crate::display::Choice, read: Option<&Picture>) -> Framebuffer {
    let bliss = choice.wallpaper.as_deref() == Some(crate::display::BLISS);
    if bliss && choice.show == crate::display::Show::Stretch {
        return ground(w, h, screens, upscaled);
    }
    let mut fb = Framebuffer::new(w.max(0), h.max(0), DESKTOP);
    let kept;
    let src: &Picture = if bliss {
        let Some(b) = wallpaper_source(w, h) else { return fb };
        kept = b;
        &kept
    } else {
        match choice.own().and(read) {
            Some(p) => p,
            None => return fb,
        }
    };
    if src.width <= 0 || src.height <= 0 {
        return fb;
    }
    let whole = [Rect::new(0, 0, w.max(0), h.max(0))];
    let screens = if screens.is_empty() { &whole[..] } else { screens };
    let lay = |fb: &mut Framebuffer, x: i32, y: i32, clip: Rect| {
        let (x0, y0) = (x.max(clip.x).max(0), y.max(clip.y).max(0));
        let (x1, y1) = ((x + src.width).min(clip.right()).min(fb.width), (y + src.height).min(clip.bottom()).min(fb.height));
        for yy in y0..y1 {
            for xx in x0..x1 {
                fb.set(xx, yy, 0xFF00_0000 | src.get(xx - x, yy - y));
            }
        }
    };
    match choice.show {
        crate::display::Show::Stretch => {
            for s in screens {
                fb.blit(&stretch(src, s.w, s.h), s.x, s.y);
            }
        }
        crate::display::Show::Center => {
            for s in screens {
                lay(&mut fb, s.x + (s.w - src.width) / 2, s.y + (s.h - src.height) / 2, *s);
            }
        }
        crate::display::Show::Tile => {
            let main = screens[0];
            let first = |m: i32, step: i32| m - (m.max(0) + step - 1) / step * step;
            let all = Rect::new(0, 0, fb.width, fb.height);
            for y in (first(main.y, src.height)..fb.height).step_by(src.height as usize) {
                for x in (first(main.x, src.width)..fb.width).step_by(src.width as usize) {
                    lay(&mut fb, x, y, all);
                }
            }
        }
    }
    fb
}

/// XP's own pictures of the desktop's icons, 32x32 and 48x48 (`art`, `xp4/icon/...`).
const MY_DOCUMENTS: [Pic; 2] = [crate::art::pic("xp4/icon/my-documents-32", Look::WinXp), crate::art::pic("xp4/icon/my-documents-48", Look::WinXp)];
const MY_COMPUTER: [Pic; 2] = [crate::art::pic("xp4/icon/my-computer-32", Look::WinXp), crate::art::pic("xp4/icon/my-computer-48", Look::WinXp)];
const NETWORK: [Pic; 2] = [crate::art::pic("xp4/icon/my-network-places-32", Look::WinXp), crate::art::pic("xp4/icon/my-network-places-48", Look::WinXp)];
const INTERNET: [Pic; 2] = [crate::art::pic("xp4/icon/internet-32", Look::WinXp), crate::art::pic("xp4/icon/internet-48", Look::WinXp)];
const BIN_EMPTY: [Pic; 2] = [crate::art::pic("xp4/icon/recycle-bin-empty-32", Look::WinXp), crate::art::pic("xp4/icon/recycle-bin-empty-48", Look::WinXp)];
const BIN_FULL: [Pic; 2] = [crate::art::pic("xp4/icon/recycle-bin-full-32", Look::WinXp), crate::art::pic("xp4/icon/recycle-bin-full-48", Look::WinXp)];
const FOLDER: [Pic; 2] = [crate::art::pic("xp4/icon/folder-32", Look::WinXp), crate::art::pic("xp4/icon/folder-48", Look::WinXp)];

/// Straight RGBA bytes as an `Icon` (`n` square).
fn rgba(bytes: &[u8], n: i32) -> Icon {
    let pixels: Vec<u32> = bytes.chunks(4).map(|p| u32::from(p[3]) << 24 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])).collect();
    Icon { width: n, height: n, pixels }
}

/// Icon `i`'s picture as XP stores it: the 32x32 (`large` false) or its own 48x48 (none for the
/// person's items, whose today's 32x32 picture is all there is). A shortcut gets the 2000 look's
/// arrow on its 32x32 (XP's own arrow is not among the owner's files yet: PROVISIONAL).
pub fn picture(d: &Desktop, i: usize, large: bool) -> Option<Icon> {
    let item = d.items.get(i)?;
    let (k, n) = if large { (1, 48) } else { (0, 32) };
    let own = |set: [Pic; 2]| Some(rgba(&set[k], n));
    let base = match &item.picture {
        Shown::System(System::MyDocuments) => own(MY_DOCUMENTS),
        Shown::System(System::MyComputer) => own(MY_COMPUTER),
        Shown::System(System::MyNetworkPlaces) => own(NETWORK),
        Shown::System(System::InternetExplorer) => own(INTERNET),
        Shown::System(System::RecycleBin) => own(if d.recycle_full { BIN_FULL } else { BIN_EMPTY }),
        Shown::System(System::WindowsExplorer | System::OutlookExpress | System::Computer | System::UserFiles | System::Network | System::ControlPanel) => None,
        Shown::Folder => own(FOLDER),
        _ if large => None,
        // A file whose picture cannot be had: the plain one for an unknown file, never nothing.
        Shown::Own(icon) => icon.clone().or_else(|| crate::file_kinds::plain(Era::Win2000, crate::theme::Depth::TrueColor, false)),
        Shown::Shell(p) => p.large.clone().or_else(|| crate::file_kinds::plain(Era::Win2000, crate::theme::Depth::TrueColor, false)),
        Shown::Kind(kind) => crate::file_kinds::picture_or_plain(Era::Win2000, crate::theme::Depth::TrueColor, *kind, &item.id, false),
        Shown::Art(a) => crate::desktop_art::picture(Era::Win2000, *a, false, SELECTED),
    };
    let mut icon = base?;
    if item.shortcut && !large {
        let arrow = crate::desktop_art::shortcut_arrow(Era::Win2000);
        for (p, a) in icon.pixels.iter_mut().zip(&arrow.pixels) {
            if a >> 24 != 0 {
                *p = *a;
            }
        }
    }
    Some(icon)
}

/// Icon `i`'s picture at its final size (`scale` times 32): at size 1 XP's own 32x32; above it
/// drawn upscaled (`upscaled`: its largest own picture, the 48, scaled smoothly to the box, never
/// in blocks) or exactly (the 32 enlarged by the way the size is drawn, as the XP bar's EXACT way).
pub fn final_picture(d: &Desktop, i: usize, scale: Scale, upscaled: bool) -> Option<Icon> {
    final_picture_with(d, i, scale, upscaled, &|_, _| None)
}

/// A live picture asked of Windows at a size: `live(file, n)` gives the file's picture at `n`×`n`
/// as far as it is read yet (the bar's store: `seven_store::picture_at`), `None` meanwhile.
pub type LivePictures<'a> = &'a dyn Fn(&str, i32) -> Option<Icon>;

/// Whether icon `i` is one of the person's own items with today's picture read from Windows (a file
/// or shortcut on their desktop), whose larger pictures Windows can give (`live_wants`); not XP's
/// own icons, a folder or a kind the look draws itself.
pub fn is_live(d: &Desktop, i: usize) -> bool {
    matches!(d.items.get(i).map(|it| &it.picture), Some(Shown::Own(Some(_)) | Shown::Shell(_)))
}

/// The pictures the XP desktop wants read at its final size (the owner, 2026-11-29: "my icons look
/// blurry and weird on my XP desktop"): each live item's file at `scale` times 32, only above size
/// 1 and only when drawn upscaled (the exact way enlarges the 32 in blocks, as its name says).
pub fn live_wants(d: &Desktop, scale: Scale, upscaled: bool) -> Vec<(String, i32)> {
    let n = scale.len(32);
    if n == 32 || !upscaled {
        return Vec::new();
    }
    (0..d.items.len()).filter(|&i| is_live(d, i)).map(|i| (d.items[i].id.clone(), n)).collect()
}

/// `src` laid over `dst` (both straight alpha, the same size).
fn over_straight(dst: &mut Icon, src: &Icon) {
    for (d, &s) in dst.pixels.iter_mut().zip(&src.pixels) {
        let sa = s >> 24;
        if sa == 0 {
            continue;
        }
        let da = *d >> 24;
        let oa = sa * 255 + da * (255 - sa);
        if oa == 0 {
            continue;
        }
        let ch = |k: u32| {
            let (sc, dc) = ((s >> k) & 0xFF, (*d >> k) & 0xFF);
            ((sc * sa * 255 + dc * da * (255 - sa) + oa / 2) / oa).min(255) << k
        };
        *d = ((oa + 127) / 255) << 24 | ch(16) | ch(8) | ch(0);
    }
}

/// `final_picture` with the live pictures known so far: above size 1, drawn upscaled, a person's
/// own item shows the picture Windows gives at the box's size (its largest frame brought down by
/// area averaging: `window_list::read_icon_at`), a shortcut its arrow enlarged over it; until that
/// picture is read, or when Windows has none as large as the box, its 32×32 enlarged smoothly as
/// before (the stand-in).
pub fn final_picture_with(d: &Desktop, i: usize, scale: Scale, upscaled: bool, live: LivePictures) -> Option<Icon> {
    let n = scale.len(32);
    if n == 32 {
        return picture(d, i, false);
    }
    if upscaled {
        if is_live(d, i)
            && let Some(mut big) = live(&d.items[i].id, n).filter(|b| b.width == n && b.height == n)
        {
            if d.items[i].shortcut {
                let arrow = crate::xp4::resample(&crate::desktop_art::shortcut_arrow(Era::Win2000), n, n);
                over_straight(&mut big, &arrow);
            }
            return Some(big);
        }
        let src = picture(d, i, true).or_else(|| picture(d, i, false))?;
        return Some(crate::xp4::resample(&src, n, n));
    }
    let p = picture(d, i, false)?;
    let pre = Framebuffer { width: 32, height: 32, pixels: p.pixels.iter().map(|&c| premultiply(c)).collect() };
    let big = scale.enlarge_premultiplied(&pre);
    Some(Icon { width: big.width, height: big.height, pixels: big.pixels.iter().map(|&c| unpremultiply(c)).collect() })
}

fn premultiply(c: u32) -> u32 {
    let a = c >> 24;
    let m = |k: u32| ((((c >> k) & 0xFF) * a + 127) / 255) << k;
    a << 24 | m(16) | m(8) | m(0)
}

fn unpremultiply(c: u32) -> u32 {
    let a = c >> 24;
    if a == 0 {
        return 0;
    }
    let m = |k: u32| ((((c >> k) & 0xFF) * 255 + a / 2) / a).min(255) << k;
    a << 24 | m(16) | m(8) | m(0)
}

/// One channel of a picture's pixel `s` (see-through `a`) over `bg` as XP's desktop laid it: a
/// channel of 128 or less one higher, then the blend rounded up (notes.md, "Compositing": the
/// closest rule found, 137 to 372 of 1024 pixels a level off, at most 2).
fn over(s: u32, a: u32, bg: u32) -> u32 {
    let s = if s <= 128 { s + 1 } else { s };
    (s * a + bg * (255 - a)).div_ceil(255).min(255)
}

/// The same, selected: a pixel more than half opaque is half picture, half 316AC5 (notes.md:
/// ((round(s a / 255) + hl + 1) >> 1) + round(bg (255 - a) / 255)); the others as plain.
fn over_selected(s: u32, a: u32, bg: u32, hl: u32) -> u32 {
    if a <= 128 {
        return over(s, a, bg);
    }
    let p = (s * a + 127) / 255;
    (((p + hl + 1) >> 1) + (bg * (255 - a) + 127) / 255).min(255)
}

/// Icon `i`'s 32x32 picture as XP's desktop shows it selected, over nothing (the picture carried by
/// a drag of files, `Desktop::drag_picture`): a pixel more than half opaque half picture, half
/// 316AC5 (`over_selected` without what is under it), the others as they are. PROVISIONAL: the
/// picture tinted as selected is a choice; XP's own dragged picture is not measured.
pub fn dragged_picture(d: &Desktop, i: usize) -> Option<Icon> {
    let mut icon = picture(d, i, false)?;
    for p in icon.pixels.iter_mut().filter(|p| **p >> 24 > 128) {
        let half = |k: u32| ((((*p >> k) & 0xFF) + ((SELECTED >> k) & 0xFF) + 1) >> 1) << k;
        *p = (*p & 0xFF00_0000) | half(16) | half(8) | half(0);
    }
    Some(icon)
}

/// Lays `icon` (straight alpha) with its corner at (x, y) of `out`, inside `clip`; `opacity` of
/// 255 is the picture as it is (a cut or dragged one shows less).
fn lay(out: &mut Framebuffer, icon: &Icon, x: i32, y: i32, clip: Rect, selected: bool, opacity: u32) {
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
            let ch = |k: u32| {
                let (s, b) = ((p >> k) & 0xFF, (bg >> k) & 0xFF);
                if selected { over_selected(s, a, b, (SELECTED >> k) & 0xFF) } else { over(s, a, b) }
            };
            out.pixels[at] = 0xFF00_0000 | ch(16) << 16 | ch(8) << 8 | ch(0);
        }
    }
}

/// Draws icon `i`'s label into `layer` (a see-through 1x picture whose corner is `origin` on the
/// desktop): the soft black shadow of every letter's pixel (notes.md: the 4x5 block from one left
/// and above to two right and three below; n letter pixels reaching a pixel give it 16 n - 3 of
/// black), then, selected, the box of 316AC5, then the white letters.
fn label_into(layer: &mut Framebuffer, origin: (i32, i32), font: &Font, lines: &[String], boxr: Rect, selected: bool) {
    let (bw, bh) = (boxr.w, boxr.h);
    let mut mask = Framebuffer::new(bw.max(0), bh.max(0), 0);
    for (n, line) in lines.iter().enumerate() {
        let x = 2 + (bw - 4 - font.measure(line)) / 2;
        font.draw(&mut mask, x, n as i32 * LINE_H, line, 0xFFFF_FFFF);
    }
    // The shadow's reach: one pixel left and above, two right, three below the box.
    let (gw, gh) = (bw + 3, bh + 4);
    let mut count = vec![0u32; (gw.max(0) * gh.max(0)) as usize];
    for ty in 0..bh {
        for tx in 0..bw {
            if mask.get(tx, ty) >> 24 == 0 {
                continue;
            }
            for dy in -1..=3 {
                for dx in -1..=2 {
                    let (cx, cy) = (tx + dx + 1, ty + dy + 1);
                    if cx >= 0 && cy >= 0 && cx < gw && cy < gh {
                        count[(cy * gw + cx) as usize] += 1;
                    }
                }
            }
        }
    }
    for cy in 0..gh {
        for cx in 0..gw {
            let n = count[(cy * gw + cx) as usize];
            let a = (16 * n as i32 - 3).clamp(0, 255) as u32;
            let (x, y) = (boxr.x + cx - 1 - origin.0, boxr.y + cy - 1 - origin.1);
            // Where two labels' shadows meet, the darker one.
            if a > 0 && x >= 0 && y >= 0 && x < layer.width && y < layer.height && layer.get(x, y) >> 24 < a {
                layer.set(x, y, a << 24);
            }
        }
    }
    if selected {
        layer.fill(Rect::new(boxr.x - origin.0, boxr.y - origin.1, bw, bh), SELECTED);
    }
    for ty in 0..bh {
        for tx in 0..bw {
            if mask.get(tx, ty) >> 24 != 0 {
                layer.set(boxr.x + tx - origin.0, boxr.y + ty - origin.1, 0xFFFF_FFFF);
            }
        }
    }
}

/// Lays the 1x `layer` (straight alpha; its corner at `origin`, a multiple of 4 in 1x pixels, so
/// that its enlargement joins the whole desktop's) over `out` at `scale`, inside `clip`, its
/// see-through values times `opacity`/255. A whole size enlarges it in blocks, as the XP style's
/// letters are; a quarter size by the way chosen for it.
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

/// Windows' focus frame (DrawFocusRect) on the 1x rectangle `r`: every other pixel of its edge,
/// those whose x + y is odd, inverted, at `scale` (each 1x pixel's screen pixels), inside `clip`.
fn focus_frame(out: &mut Framebuffer, r: Rect, scale: Scale, clip: Rect) {
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    let mut dot = |x: i32, y: i32| {
        if (x + y).rem_euclid(2) != 1 {
            return;
        }
        let s = scale.rect(Rect::new(x, y, 1, 1));
        for fy in s.y.max(clip.y).max(0)..s.bottom().min(clip.bottom()).min(out.height) {
            for fx in s.x.max(clip.x).max(0)..s.right().min(clip.right()).min(out.width) {
                let at = (fy * out.width + fx) as usize;
                out.pixels[at] ^= 0x00FF_FFFF;
            }
        }
    };
    for x in r.x..r.right() {
        dot(x, r.y);
        if r.h > 1 {
            dot(x, r.bottom() - 1);
        }
    }
    for y in r.y + 1..r.bottom() - 1 {
        dot(r.x, y);
        if r.w > 1 {
            dot(r.right() - 1, y);
        }
    }
}

fn intersects(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// Paints the part `region` (desktop pixels at 1x) of the XP desktop `d` into `out`, which holds
/// the whole desktop at the screen's own pixels (`scale` times the 1x area), from `ground` (the
/// same size: `ground()`): the wallpaper, every icon that reaches into it, the selection rectangle,
/// the dragged icons and the rename box. Returns the screen pixels painted.
#[allow(clippy::too_many_arguments)] // a painter's inputs, as `paint_with`'s: a struct would only rename them
pub fn paint(out: &mut Framebuffer, ground: &Framebuffer, d: &Desktop, theme: &Theme, font: &Font, scale: Scale, upscaled: bool, region: Rect) -> Rect {
    paint_with(out, ground, d, theme, font, scale, upscaled, region, &|_, _| None)
}

/// `paint` with the live pictures read so far (`final_picture_with`).
#[allow(clippy::too_many_arguments)]
pub fn paint_with(out: &mut Framebuffer, ground: &Framebuffer, d: &Desktop, theme: &Theme, font: &Font, scale: Scale, upscaled: bool, region: Rect, live: LivePictures) -> Rect {
    // A 1x area on whole multiples of 4, so that a quarter size's enlargement joins the rest.
    let x0 = (region.x - 3).div_euclid(4) * 4;
    let y0 = (region.y - 4).div_euclid(4) * 4;
    let x1 = (region.right() + 3 + 3).div_euclid(4) * 4;
    let y1 = (region.bottom() + 4 + 3).div_euclid(4) * 4;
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
    let mut layer = Framebuffer::new(r.w, r.h, 0);
    let mut rings = Vec::new();
    let renaming = d.renaming();
    for i in d.paint_order() {
        if !intersects(d.bounds(font, i), r) {
            continue;
        }
        let selected = d.shows_selected(i, d.active) && renaming != Some(i);
        let pic = d.icon_rect(i);
        if let Some(icon) = final_picture_with(d, i, scale, upscaled, live) {
            let opacity = if d.is_faded(i) { 128 } else { 255 };
            lay(out, &icon, scale.at(pic.x), scale.at(pic.y), clip, selected, opacity);
        }
        if renaming == Some(i) {
            continue;
        }
        let (lines, boxr) = d.label(font, i);
        label_into(&mut layer, (r.x, r.y), font, &lines, boxr, selected);
        if d.active && d.focus == Some(i) && d.keys_used {
            rings.push(boxr);
        }
    }
    d.paint_rename(&mut layer, theme, font, r);
    lay_layer(out, &layer, (r.x, r.y), scale, clip, 255);
    if let Some((delta, items)) = d.drag_now() {
        // Each dragged icon as it shows selected, see-through (the 2000 look's way: PROVISIONAL).
        let mut dragged = Framebuffer::new(r.w, r.h, 0);
        for &i in items.iter().filter(|&&i| i < d.items.len()) {
            let pic = d.icon_rect(i);
            if let Some(icon) = final_picture_with(d, i, scale, upscaled, live) {
                lay(out, &icon, scale.at(pic.x + delta.0), scale.at(pic.y + delta.1), clip, true, DRAG_ALPHA);
            }
            let (lines, boxr) = d.label(font, i);
            let moved = Rect::new(boxr.x + delta.0, boxr.y + delta.1, boxr.w, boxr.h);
            label_into(&mut dragged, (r.x, r.y), font, &lines, moved, true);
        }
        lay_layer(out, &dragged, (r.x, r.y), scale, clip, DRAG_ALPHA);
    }
    for ring in rings.into_iter().chain(d.band_now()) {
        focus_frame(out, ring, scale, clip);
    }
    clip
}

#[cfg(test)]
mod tests {
    use super::*;

    fn private() -> std::path::PathBuf {
        match std::env::var_os("BEVEL95_PRIVATE") {
            Some(p) => std::path::PathBuf::from(p),
            None => std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("private"),
        }
    }

    /// FNV-1a over the pixels' red, green and blue.
    fn fnv(p: &Picture) -> u64 {
        p.pixels.iter().flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8]).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }

    fn tahoma() -> Font {
        crate::text::stored("Tahoma", 11, false).expect("Tahoma 8")
    }

    /// The disc's bliss.jpg decodes to the installed Bliss.bmp's pixels: their fingerprint, taken
    /// from the BMP by the ignored test below (which compares every pixel).
    #[test]
    fn bliss_is_xps_own_picture() {
        let p = wallpaper_source(800, 600).expect("decoded");
        assert_eq!((p.width, p.height, fnv(&p)), (800, 600, 0x78EF_1303_BBAD_3BBD));
        assert_eq!(BLISS_FILE.len(), 51_127, "the disc's file as it is");
    }

    #[test]
    fn the_stretch_aligns_the_edges_and_ends_one_level_dark() {
        let src = Picture { width: 3, height: 2, pixels: vec![0xFF0A_1420, 0xFF64_6464, 0xFFC8_FF00, 0xFF00_0000, 0xFFFF_FFFF, 0xFF80_8080] };
        let out = stretch(&src, 7, 5);
        let less = |p: u32| 0xFF00_0000 | [16, 8, 0].iter().map(|&k| (((p >> k) & 0xFF).saturating_sub(1)) << k).fold(0, |a, b| a | b);
        assert_eq!(out.get(0, 0), less(src.pixels[0]));
        assert_eq!(out.get(6, 0), less(src.pixels[2]));
        assert_eq!(out.get(0, 4), less(src.pixels[3]));
        assert_eq!(out.get(6, 4), less(src.pixels[5]));
        // A flat picture shows its value less one, 0 stays 0.
        let flat = Picture { width: 4, height: 4, pixels: vec![0xFF00_7F01; 16] };
        assert!(stretch(&flat, 13, 9).pixels.iter().all(|&p| p == 0xFF00_7E00));
        // Bliss over a 1024x768 screen: the first pixel is Bliss's own, one level darker; over
        // its own 800x600 every pixel is Bliss's own.
        let bliss = wallpaper_source(800, 600).unwrap();
        assert_eq!(stretch(&bliss, 1024, 768).get(0, 0), less(bliss.pixels[0]));
        assert_eq!(stretch(&bliss, 800, 600).pixels, bliss.pixels);
    }

    /// The icons' measured places (notes.md, 800x600 with the 30-pixel bar) and the corner rule at
    /// the other captured screens.
    #[test]
    fn the_icons_stand_where_xp_put_them() {
        let mut d = Desktop::new_xp(Rect::new(0, 0, 800, 570));
        d.show_internet(true);
        let names: Vec<&str> = d.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["My Documents", "My Computer", "My Network Places", "Internet Explorer", "Recycle Bin"]);
        let at: Vec<(i32, i32)> = (0..5).map(|i| (d.icon_rect(i).x, d.icon_rect(i).y)).collect();
        assert_eq!(at, [(24, 2), (24, 83), (24, 164), (24, 245), (744, 488)]);
        let font = tahoma();
        // The label boxes as measured selected: My Computer x 6..73, y 119..133; My Network Places
        // (two lines) x 10..70, y 200..227; Recycle Bin x 731..788, y 524..538.
        let boxes: Vec<Rect> = [1, 2, 4].iter().map(|&i| d.label(&font, i).1).collect();
        assert_eq!(boxes, [Rect::new(6, 119, 68, 15), Rect::new(10, 200, 61, 28), Rect::new(731, 524, 58, 15)]);
        assert_eq!(d.label(&font, 2).0, ["My Network", "Places"]);
        assert_eq!(d.label(&font, 3).0, ["Internet", "Explorer"]);
        assert_eq!(d.label(&font, 0).0, ["My Documents"]);
        // Without Bevel95's browser there is no Internet icon.
        d.show_internet(false);
        assert!(d.items.iter().all(|i| i.id != System::InternetExplorer.id()));
        // Other screens: the bin 56 from the right edge, on the last whole row.
        for (w, h) in [(1024, 738), (1280, 994), (1280, 770), (640, 450)] {
            let d = Desktop::new_xp(Rect::new(0, 0, w, h));
            let bin = d.index_of(System::RecycleBin.id()).unwrap();
            let r = d.icon_rect(bin);
            assert_eq!((r.x, r.y), (w - 56, 2 + 81 * (h / 81 - 1)), "{w}x{h}");
        }
    }

    /// A drag of My Computer on XP's desktop carries XP's own picture, selected (it carried the
    /// 2000 look's).
    #[test]
    fn a_dragged_icon_carries_xps_own_picture() {
        let font = tahoma();
        let d = Desktop::new_xp(Rect::new(0, 0, 800, 570));
        let i = d.index_of(System::MyComputer.id()).unwrap();
        let (pic, x0, y0) = d.drag_picture(&crate::theme::WINXP_DIALOGS, &font, &[i], 0).unwrap();
        let r = d.icon_rect(i);
        let xp = dragged_picture(&d, i).unwrap();
        assert_ne!(xp.pixels, picture(&d, i, false).unwrap().pixels, "selected: tinted");
        for (k, &p) in xp.pixels.iter().enumerate().filter(|(_, p)| **p >> 24 >= 0x80) {
            let got = pic.get(r.x + k as i32 % 32 - x0, r.y + k as i32 / 32 - y0);
            assert_eq!(got & 0xFF_FFFF, p & 0xFF_FFFF, "pixel {k}");
        }
    }

    /// The classic looks never ask for an XP picture or place: their icons, grid and file stay.
    #[test]
    fn the_classic_desktops_are_untouched() {
        for era in Era::ALL {
            let d = Desktop::new(era, Rect::new(0, 0, 800, 572));
            assert!(!d.is_xp());
            assert!(d.items.iter().all(|i| i.id != System::MyNetworkPlaces.id()));
            for i in 0..d.items.len() {
                let r = d.icon_rect(i);
                assert_eq!(((r.x - 21) % 75, (r.y - 2) % 75), (0, 0));
            }
        }
    }

    /// desktop.txt keeps both arrangements: each desktop reads its own lines and writes the
    /// other's back as they were; a file from before the XP desktop is read and written back
    /// without loss, and an older Bevel95 skips the XP lines (they start with "xp ").
    #[test]
    fn desktop_txt_keeps_both_arrangements() {
        let old = "# old\narrange = type\nauto_arrange = no\ninternet_explorer = arranged\n0 0 ::my-documents\n75 150 C:\\Desk\\a.txt\n";
        let mut classic = Desktop::new(Era::Win2000, Rect::new(0, 0, 800, 572));
        classic.load_places(old);
        let classic_text = classic.places_text();
        for line in ["arrange = type", "auto_arrange = no", "internet_explorer = arranged", "0 0 ::my-documents", "75 150 C:\\Desk\\a.txt"] {
            assert!(classic_text.lines().any(|l| l == line), "{line} kept");
        }
        // The XP desktop reads none of the classic lines and keeps them all.
        let mut xp = Desktop::new_xp(Rect::new(0, 0, 800, 570));
        xp.load_places(&classic_text);
        assert_eq!(xp.arrangement(), crate::desktop_icons::Arrange::Name);
        xp.set_arrange(crate::desktop_icons::Arrange::Size);
        xp.line_up();
        let both = xp.places_text();
        for line in classic_text.lines().filter(|l| !l.starts_with('#')) {
            assert!(both.lines().any(|l| l == line), "{line} kept by the XP desktop");
        }
        assert!(both.lines().any(|l| l == "xp arrange = size"));
        // Read back by a classic desktop: its own as before, the XP lines kept.
        let mut again = Desktop::new(Era::Win2000, Rect::new(0, 0, 800, 572));
        again.load_places(&both);
        assert_eq!(again.arrangement(), crate::desktop_icons::Arrange::Type);
        let text = again.places_text();
        assert!(text.lines().any(|l| l == "xp arrange = size"));
        assert_eq!(text.lines().filter(|l| l.starts_with("xp ")).count(), both.lines().filter(|l| l.starts_with("xp ")).count());
        // An XP line means nothing to the classic reading (an older Bevel95 reads the same way).
        assert!(again.places_text().lines().filter(|l| !l.starts_with("xp ") && !l.starts_with('#')).all(|l| classic_text.contains(l)));
    }

    /// The upscaled way draws the 48 smoothly to the box; the exact way the 32 in blocks; size 1
    /// XP's own 32.
    #[test]
    fn pictures_follow_the_size_and_the_way() {
        let d = Desktop::new_xp(Rect::new(0, 0, 800, 570));
        let one = final_picture(&d, 1, Scale::ONE, true).unwrap();
        assert_eq!(one.pixels, rgba(&MY_COMPUTER[0], 32).pixels);
        let up = final_picture(&d, 1, Scale::whole(2), true).unwrap();
        assert_eq!((up.width, up.height), (64, 64));
        let exact = final_picture(&d, 1, Scale::whole(2), false).unwrap();
        let blocky = (0..32).all(|y| (0..32).all(|x| exact.pixels[(2 * y * 64 + 2 * x) as usize] == exact.pixels[((2 * y + 1) * 64 + 2 * x + 1) as usize]));
        assert!(blocky, "the exact way enlarges in blocks");
        assert_ne!(up.pixels, exact.pixels, "the upscaled way is drawn from the 48");
        assert_eq!(final_picture(&d, 1, Scale::from_quarters(6), true).unwrap().pixels, rgba(&MY_COMPUTER[1], 48).pixels, "1.5: the native 48");
    }

    /// A made-up soft picture of `n`×`n` (a disc fading out), as today's Windows gives them.
    fn soft(n: i32, color: u32) -> Icon {
        let c = (n as f64 - 1.0) / 2.0;
        let pixels = (0..n * n)
            .map(|k| {
                let (x, y) = ((k % n) as f64 - c, (k / n) as f64 - c);
                let a = ((n as f64 * 0.45 - (x * x + y * y).sqrt()) * 128.0).clamp(0.0, 255.0) as u32;
                if a == 0 { 0 } else { a << 24 | color }
            })
            .collect();
        Icon { width: n, height: n, pixels }
    }

    fn with_item(shortcut: bool) -> Desktop {
        let mut d = Desktop::new_xp(Rect::new(0, 0, 800, 570));
        d.set_files(vec![crate::desktop_icons::Item {
            id: "C:\\Desk\\Thing.lnk".into(),
            name: "Thing".into(),
            picture: Shown::Own(Some(soft(32, 0x2080E0))),
            shortcut,
            folder: false,
            type_name: String::new(),
            size: 1,
            modified: 0,
        }]);
        d
    }

    /// The owner's blurry icons: a person's own item above size 1 shows Windows' picture at the box's
    /// size once it is read (never the 32 enlarged); until then, or without one, the 32 enlarged
    /// smoothly as before; the exact way and size 1 as before; XP's own icons never ask.
    #[test]
    fn the_persons_items_are_sharp_above_size_1() {
        let d = with_item(false);
        let i = d.index_of("C:\\Desk\\Thing.lnk").unwrap();
        assert!(is_live(&d, i));
        assert!((0..d.items.len()).filter(|&k| k != i).all(|k| !is_live(&d, k)), "XP's own icons are not asked for");
        for (quarters, n) in [(6, 48), (8, 64), (12, 96)] {
            let scale = Scale::from_quarters(quarters);
            assert_eq!(live_wants(&d, scale, true), vec![("C:\\Desk\\Thing.lnk".to_string(), n)]);
            let sharp = soft(n, 0x2080E0);
            let live = |file: &str, size: i32| (file == "C:\\Desk\\Thing.lnk" && size == n).then(|| sharp.clone());
            assert_eq!(final_picture_with(&d, i, scale, true, &live).unwrap(), sharp, "{n}: Windows' own picture at the box's size");
            // Not read yet: the stand-in, the 32 enlarged smoothly (as before).
            let stand_in = final_picture_with(&d, i, scale, true, &|_, _| None).unwrap();
            assert_eq!(stand_in, crate::xp4::resample(&soft(32, 0x2080E0), n, n));
            // A picture of the wrong size is never drawn.
            let wrong = |_: &str, _: i32| Some(soft(32, 0xFF0000));
            assert_eq!(final_picture_with(&d, i, scale, true, &wrong).unwrap(), stand_in);
        }
        // Size 1 and the exact way: nothing asked, the 32 as before.
        assert!(live_wants(&d, Scale::ONE, true).is_empty());
        assert!(live_wants(&d, Scale::whole(2), false).is_empty());
        let any = |_: &str, _: i32| Some(soft(64, 0xFF0000));
        assert_eq!(final_picture_with(&d, i, Scale::ONE, true, &any).unwrap(), soft(32, 0x2080E0));
        assert_eq!(final_picture_with(&d, i, Scale::whole(2), false, &any), final_picture(&d, i, Scale::whole(2), false));
        // A shortcut gets its arrow over the sharp picture (the arrow's black lies in the corner).
        let d = with_item(true);
        let i = d.index_of("C:\\Desk\\Thing.lnk").unwrap();
        let sharp = |_: &str, _: i32| Some(soft(64, 0x2080E0));
        let with_arrow = final_picture_with(&d, i, Scale::whole(2), true, &sharp).unwrap();
        assert_ne!(with_arrow, soft(64, 0x2080E0));
        assert_eq!(with_arrow.pixels[(32 * 64 + 32) as usize], soft(64, 0x2080E0).pixels[(32 * 64 + 32) as usize], "the middle untouched");
    }

    /// XP showed full-color soft icons: the old style (`icon_style`) never reaches the XP desktop,
    /// even for a picture the readers converted for the classic looks.
    #[test]
    fn the_old_style_never_reaches_the_xp_desktop() {
        use crate::icon_style::{Live, prepare};
        let today = soft(32, 0x10C070);
        let back = prepare(Live::from_windows(today.clone()), || None);
        assert!(crate::icon_style::shown(&crate::theme::WIN2000, &today).is_some(), "converted for the classic looks");
        assert!(crate::icon_style::shown(&crate::theme::WINXP, &today).is_none());
        let mut d = Desktop::new_xp(Rect::new(0, 0, 800, 570));
        d.set_files(vec![crate::desktop_icons::Item {
            id: "C:\\Desk\\b.txt".into(),
            name: "b".into(),
            picture: Shown::Own(Some(back)),
            shortcut: false,
            folder: false,
            type_name: String::new(),
            size: 1,
            modified: 0,
        }]);
        let i = d.index_of("C:\\Desk\\b.txt").unwrap();
        assert_eq!(final_picture(&d, i, Scale::ONE, true).unwrap(), today, "today's picture, unconverted");
        assert_eq!(final_picture(&d, i, Scale::whole(2), true).unwrap(), crate::xp4::resample(&today, 64, 64));
    }

    #[test]
    #[ignore = "needs the owner's XP files in private/probes/xp-desktop"]
    fn bliss_decodes_to_the_installed_bitmap() {
        let bmp = std::fs::read(private().join("probes/xp-desktop/files/installed/WINDOWS/Web/Wallpaper/Bliss.bmp")).expect("Bliss.bmp");
        let ours = wallpaper_source(800, 600).expect("decoded");
        assert_eq!((ours.width, ours.height), (800, 600));
        let mut differ = 0;
        let mut worst = 0;
        for y in 0..600usize {
            for x in 0..800usize {
                let o = 54 + (599 - y) * 2400 + x * 3;
                let want = [bmp[o + 2], bmp[o + 1], bmp[o]];
                let p = ours.pixels[y * 800 + x];
                let got = [(p >> 16) as u8, (p >> 8) as u8, p as u8];
                if want != got {
                    differ += 1;
                    worst = worst.max((0..3).map(|k| (i32::from(want[k]) - i32::from(got[k])).abs()).max().unwrap());
                }
            }
        }
        println!("Bliss: {differ} of 480000 pixels differ (at most {worst}); fnv {:016X}", fnv(&ours));
        assert_eq!(differ, 0, "at most {worst} levels");
    }
}

#[cfg(test)]
mod ground_tests {
    use super::*;
    use crate::display::{Choice, Show};

    /// XP's Display Properties' choice on the XP desktop: (None) is XP's colour; Bliss centred and
    /// tiled at its own 800x600 pixels; a person's own picture only once read.
    #[test]
    fn the_ground_follows_xps_choice() {
        let (w, h) = (1000, 700);
        let none = Choice { wallpaper: None, show: Show::Stretch, pattern: None };
        assert!(ground_for(w, h, &[], false, &none, None).pixels.iter().all(|&p| p == DESKTOP));
        let bliss = wallpaper_source(800, 600).unwrap();
        let center = Choice { wallpaper: Some(crate::display::BLISS.into()), show: Show::Center, pattern: None };
        let fb = ground_for(w, h, &[], false, &center, None);
        assert_eq!(fb.get(0, 0), DESKTOP);
        assert_eq!(fb.get(100, 50) & 0xFF_FFFF, bliss.get(0, 0) & 0xFF_FFFF);
        let tile = Choice { show: Show::Tile, ..center.clone() };
        let fb = ground_for(w, h, &[], false, &tile, None);
        assert_eq!(fb.get(800, 0) & 0xFF_FFFF, bliss.get(0, 0) & 0xFF_FFFF);
        assert_eq!(fb.get(999, 650) & 0xFF_FFFF, bliss.get(199, 50) & 0xFF_FFFF);
        // Stretched: exactly the first version's ground.
        let stretch = Choice { show: Show::Stretch, ..center };
        assert_eq!(ground_for(64, 48, &[], false, &stretch, None).pixels, ground(64, 48, &[], false).pixels);
        // The person's own picture, not read yet: XP's colour; read: drawn.
        let own = Choice { wallpaper: Some("C:\\a.png".into()), show: Show::Center, pattern: None };
        assert!(ground_for(20, 10, &[], false, &own, None).pixels.iter().all(|&p| p == DESKTOP));
        let pic = Picture { width: 2, height: 2, pixels: vec![0xFF11_2233; 4] };
        let fb = ground_for(20, 10, &[], false, &own, Some(&pic));
        assert_eq!((fb.get(9, 4), fb.get(0, 0)), (0xFF11_2233, DESKTOP));
    }
}