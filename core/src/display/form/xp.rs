//! XP's Display Properties under the XP style: the Desktop tab alone (2026-12-02; the owner's
//! decision "Ok let's do XP controls the window etc."), from XP's own dialog template (shell32.dll
//! dialog 29952 "Desktop", 252 x 218 dialog units at Tahoma 8's 6 x 13 base units) and the owner's XP
//! captures (`private/probes/xp-display/notes.md`; `winxp-truecolor-display-desktop`).
//!
//! Places are the window's classic picture's (XP's frame adds its 7 taller rows above, as for every
//! Bevel95 window under the XP style): XP's page starts at (14, 58) in XP's window, (14, 51) here.
//! The monitor is XP's own drawing cut from the capture (its screen see-through: the preview is
//! drawn there); the Background list holds (None), Bliss and the person's own picture (XP's other
//! wallpapers are not in Bevel95); Position offers Center, Tile and Stretch as XP did; Color is
//! grayed showing XP's desktop colour 004E98 (Bevel95 keeps XP's colour); Customize Desktop...
//! opens Desktop Items.

use super::{DisplayProperties, Kind, List, NONE, Page, Part, TAB_PAD, Which, BUTTONS, BUTTONS_Y, PAGE, focus_dots};
use crate::display::saver;
use crate::art::Look;
use crate::dialog::{self, TitleButtons};
use crate::display::{self, Picture, Show};
use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::{Font, Fonts};
use crate::theme::{Theme, rgb};

/// The monitor control (page 94, 11; 188 x 174) and its screen inside it.
pub(super) const MONITOR: (i32, i32) = (108, 62);
const MONITOR_W: i32 = 188;
pub(super) const SCREEN: Rect = Rect::new(17, 22, 152, 112);
/// The Background list (page 10, 206; 272 x 114) and its rows (small icons, 17 apart).
pub(super) const LIST: Rect = Rect::new(24, 257, 272, 114);
pub(super) const ROW: i32 = 17;
const BROWSE: Rect = Rect::new(306, 257, 75, 23);
/// The Position list's field (page 292, 257 as XP placed it; 75 x 21 closed).
pub(super) const POSITION: Rect = Rect::new(306, 308, 75, 21);
const COLOR: Rect = Rect::new(306, 355, 75, 21);
const CUSTOMIZE: Rect = Rect::new(24, 376, 135, 23);
/// The labels: "Bac&kground:", "&Position:", "&Color:".
const LABELS: [((i32, i32), &str); 3] = [((24, 238), "Bac&kground:"), ((306, 292), "&Position:"), ((306, 339), "&Color:")];
/// The tab row's first tab and its height (the classic sheet's metrics, which XP's tabs share).
const TAB_X: i32 = 11;
const TAB_Y: i32 = 31;
const TAB_H: i32 = 18;
/// XP's desktop colour, the Color button's swatch and the preview's ground.
const DESKTOP: u32 = crate::xp_desktop::DESKTOP;
/// A grayed control's text (XP's GrayText under Luna, measured on the captures' grayed Apply).
const GRAYED: u32 = 0xFFA1_A192;

const MONITOR_ART: crate::art::Pic = crate::art::pic("xp/display-monitor", Look::WinXp);
const NONE_ART: crate::art::Pic = crate::art::pic("xp/display-none", Look::WinXp);
const JPEG_ART: crate::art::Pic = crate::art::pic("xp/display-jpeg", Look::WinXp);
const BITMAP_ART: crate::art::Pic = crate::art::pic("xp/display-bitmap", Look::WinXp);
const BITMAP_SEL_ART: crate::art::Pic = crate::art::pic("xp/display-bitmap-sel", Look::WinXp);

/// The Background list's entries: "(None)", Bliss (a bitmap, as XP listed it), then the person's own
/// pictures in the order they came (as Windows 98's list added one; XP's capture shows none).
pub(super) fn entries(own: &[String]) -> Vec<(String, Option<String>, Kind)> {
    let mut list = vec![(NONE.to_string(), None, Kind::None), (display::BLISS.to_string(), Some(display::BLISS.to_string()), Kind::Bitmap)];
    for path in own {
        let ending = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        let kind = if matches!(ending.as_str(), "bmp" | "dib") { Kind::Bitmap } else { Kind::Picture };
        list.push((display::own_name(path).to_string(), Some(path.clone()), kind));
    }
    list
}

/// `src` made `w` x `h` by averaging what each new pixel covers (shrinking) or the nearest pixel
/// (growing): the preview's small copies (XP drew them smooth; its exact rule was not measured,
/// PROVISIONAL).
fn smaller(src: &Picture, w: i32, h: i32) -> Picture {
    let (w, h) = (w.max(1), h.max(1));
    let mut pixels = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let (y0, y1) = (y * src.height / h, ((y + 1) * src.height / h).max(y * src.height / h + 1).min(src.height));
        for x in 0..w {
            let (x0, x1) = (x * src.width / w, ((x + 1) * src.width / w).max(x * src.width / w + 1).min(src.width));
            let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let p = src.get(xx, yy);
                    r += u64::from((p >> 16) & 0xFF);
                    g += u64::from((p >> 8) & 0xFF);
                    b += u64::from(p & 0xFF);
                    n += 1;
                }
            }
            let n = n.max(1);
            pixels.push(0xFF00_0000 | ((r / n) as u32) << 16 | ((g / n) as u32) << 8 | (b / n) as u32);
        }
    }
    Picture { width: w, height: h, pixels }
}

/// What the monitor's screen shows of `picture` shown `show`: its 152 x 112 pixels, see-through (0)
/// where it does not reach. Stretched over the small screen, or made smaller as the screen is
/// (XP's 800 x 600 to 152 x 112, as the classic looks' monitor) and centred or tiled.
pub(super) fn monitor_layer(picture: &Picture, show: Show) -> Picture {
    let s = SCREEN;
    let mut pixels = vec![0u32; (s.w * s.h) as usize];
    if picture.width > 0 && picture.height > 0 {
        match show {
            Show::Stretch => return smaller(picture, s.w, s.h),
            _ => {
                let (w, h) = display::in_monitor(picture.width, picture.height);
                let small = smaller(picture, w, h);
                let (cx, cy) = ((s.w - w) / 2, (s.h - h) / 2);
                for y in 0..s.h {
                    for x in 0..s.w {
                        let (sx, sy) = if show == Show::Tile { (x % w, y % h) } else { (x - cx, y - cy) };
                        if (0..w).contains(&sx) && (0..h).contains(&sy) {
                            pixels[(y * s.w + x) as usize] = small.get(sx, sy);
                        }
                    }
                }
            }
        }
    }
    Picture { width: s.w, height: s.h, pixels }
}

thread_local! {
    /// Bliss's small copies for the monitor, one per way of showing (made once).
    static BLISS_LAYERS: std::cell::RefCell<Option<Vec<Picture>>> = const { std::cell::RefCell::new(None) };
}

fn bliss_layer(show: Show) -> Option<Picture> {
    BLISS_LAYERS.with(|b| {
        let mut b = b.borrow_mut();
        if b.is_none() {
            let src = crate::xp_desktop::wallpaper_source(800, 600)?;
            *b = Some(Show::ALL.iter().map(|&s| monitor_layer(&src, s)).collect());
        }
        let at = Show::ALL.iter().position(|&s| s == show)?;
        b.as_ref().and_then(|l| l.get(at).cloned())
    })
}

fn small_icon(bytes: &[u8]) -> Icon {
    crate::luna::icon_of(bytes, 16)
}

impl DisplayProperties {
    /// The tab's rectangle (the only one: Desktop).
    /// The tabs in a row: Desktop, and Screen Saver once the host hands the page in.
    fn xp_tabs(&self, font: &Font) -> Vec<Rect> {
        let mut x = TAB_X;
        self.pages
            .iter()
            .map(|page| {
                let w = font.measure(page.title()) + 2 * TAB_PAD;
                let r = Rect::new(x, TAB_Y, w, TAB_H);
                x += w;
                r
            })
            .collect()
    }

    /// Every part with its rectangle, the topmost first.
    pub(super) fn xp_parts(&self, fonts: &Fonts) -> Vec<(Part, Rect)> {
        let mut parts: Vec<(Part, Rect)> = Vec::new();
        if let Some(frame) = self.drop_frame() {
            for i in 0..self.show_choices().len() {
                parts.push((Part::ShowRow(i), Rect::new(frame.x + 1, frame.y + 1 + i as i32 * super::DROP_ROW, frame.w - 2, super::DROP_ROW)));
            }
        }
        let (help, close) = dialog::title_button_rects(super::SIZE.0);
        parts.extend([(Part::TitleHelp, help), (Part::TitleClose, close)]);
        for (i, t) in self.xp_tabs(fonts.regular).into_iter().enumerate() {
            let r = if i == self.page { Rect::new(t.x - 2, t.y - 2, t.w + 4, t.h + 2) } else { t };
            parts.push((Part::Tab(i), r));
        }
        if let (Page::ScreenSaver, Some(page)) = (self.current_page(), self.saver.as_ref()) {
            parts.extend(saver::parts(page));
            for (part, x) in BUTTONS {
                parts.push((part, Rect::new(x, BUTTONS_Y, 75, 23)));
            }
            return parts;
        }
        let list = &self.wallpapers;
        parts.extend(list.scroll_parts(Which::Wallpaper));
        parts.extend(list.shown_rows().into_iter().map(|(i, r)| (Part::Row(Which::Wallpaper, i), r)));
        parts.push((Part::List(Which::Wallpaper), list.rect));
        parts.extend([(Part::Browse, BROWSE), (Part::ShowList, POSITION), (Part::ColorButton, COLOR), (Part::CustomizeDesktop, CUSTOMIZE)]);
        for (part, x) in BUTTONS {
            parts.push((part, Rect::new(x, BUTTONS_Y, 75, 23)));
        }
        parts
    }

    /// The monitor at (x, y) with the page's choice drawn small on its screen.
    pub(super) fn paint_xp_monitor(&self, fb: &mut Framebuffer, x: i32, y: i32) {
        let art = crate::luna::icon_of(MONITOR_ART, MONITOR_W);
        for yy in 0..art.height {
            for xx in 0..art.width {
                let p = art.pixels[(yy * art.width + xx) as usize];
                if p >> 24 != 0 {
                    fb.set(x + xx, y + yy, p | 0xFF00_0000);
                }
            }
        }
        let mut screen = Framebuffer::new(SCREEN.w, SCREEN.h, DESKTOP);
        let layer = if self.shown.wallpaper.as_deref() == Some(display::BLISS) {
            bliss_layer(self.shown.show)
        } else {
            self.read_now().cloned()
        };
        if let Some(l) = layer {
            for (i, &p) in l.pixels.iter().enumerate() {
                if p >> 24 != 0 {
                    screen.pixels[i] = p | 0xFF00_0000;
                }
            }
        }
        fb.blit(&screen, x + SCREEN.x, y + SCREEN.y);
    }

    /// Paints the whole window under the XP style (Luna's controls; the frame is XP's, made from the
    /// classic frame painted here).
    pub(super) fn paint_xp(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let c = &theme.colors;
        let font = fonts.regular;
        let keys = self.show_keys;
        let held = |part: Part| self.pressed == Some(part);
        let parts = self.xp_parts(fonts);
        let rect = |part: Part| parts.iter().find(|(p, _)| *p == part).map(|&(_, r)| r);
        let buttons = TitleButtons {
            help: rect(Part::TitleHelp).map(|r| (r, held(Part::TitleHelp))),
            close: rect(Part::TitleClose).map(|r| (r, held(Part::TitleClose))),
        };
        dialog::window_frame(fb, theme, fonts, self.era, self.title(), &buttons);
        let tabs = self.xp_tabs(font);
        for (i, &t) in tabs.iter().enumerate() {
            if i != self.page {
                crate::properties::tab(fb, c, t);
                font.draw(fb, t.x + TAB_PAD, t.y + 3, self.pages[i].title(), c.text);
            }
        }
        crate::properties::page_frame(fb, c, PAGE);
        if let Some(&t) = tabs.get(self.page) {
            let drawn = Rect::new(t.x - 2, t.y - 2, t.w + 4, t.h + 3);
            crate::properties::front_tab(fb, c, drawn);
            font.draw(fb, t.x + TAB_PAD, drawn.y + 3, self.pages[self.page].title(), c.text);
            if self.focus == Part::Tab(self.page) && keys {
                dialog::focus_dots(fb, t.inset(1, 1, 1, 1), (0, 0), c.text);
            }
        }

        let framed = self.default_button();
        let button = |fb: &mut Framebuffer, part: Part, label: &str| {
            if let Some(r) = rect(part) {
                let focused = self.focus == part && keys;
                dialog::push_button(fb, theme, font, r, label, framed == part, held(part), focused, self.enabled(part), keys);
            }
        };
        if let (Page::ScreenSaver, Some(page)) = (self.current_page(), self.saver.as_ref()) {
            // XP's monitor with a black screen: the host's preview child window
            // covers it while a saver is chosen.
            self.paint_xp_monitor(fb, MONITOR.0, MONITOR.1);
            fb.fill(self.saver_preview_rect(), rgb(0x000000));
            saver::paint_controls(fb, theme, font, page, self.focus, self.pressed, keys);
            for (part, label) in [(Part::Ok, "OK"), (Part::Cancel, "Cancel"), (Part::Apply, "&Apply")] {
                button(fb, part, label);
            }
            return;
        }

        self.paint_xp_monitor(fb, MONITOR.0, MONITOR.1);
        for ((x, y), label) in LABELS {
            let ink = if label == "&Color:" { GRAYED } else { c.text };
            font.draw_label(fb, (x, y), label, i32::MAX, ink, keys);
        }
        self.paint_xp_list(fb, theme, font);

        button(fb, Part::Browse, "&Browse...");
        button(fb, Part::CustomizeDesktop, "Customize &Desktop...");
        self.paint_xp_position(fb, theme, font);
        paint_color_button(fb);
        for (part, label) in [(Part::Ok, "OK"), (Part::Cancel, "Cancel"), (Part::Apply, "&Apply")] {
            button(fb, part, label);
        }
        // The open Position list, over everything (PROVISIONAL: XP's dropped list was not captured).
        if let (Some(hover), Some(frame)) = (self.drop, self.drop_frame()) {
            fb.fill(frame, rgb(0xFFFFFF));
            fb.frame(frame, c.text, c.text);
            for (i, show) in self.show_choices().iter().enumerate() {
                let row = Rect::new(frame.x + 1, frame.y + 1 + super::DROP_ROW * i as i32, frame.w - 2, super::DROP_ROW);
                let ink = if i == hover {
                    fb.fill(row, c.menu_highlight);
                    c.menu_highlight_text
                } else {
                    c.text
                };
                font.draw(fb, row.x + 2, row.y, show.label(), ink);
            }
        }
    }

    /// The Background list: Luna's 1-pixel box, each entry's 16-pixel picture and its name, the
    /// selected name in the selection colour while the list has the keyboard (the face colour's box
    /// otherwise), a selected bitmap's picture as XP drew it selected.
    fn paint_xp_list(&self, fb: &mut Framebuffer, theme: &Theme, font: &Font) {
        let c = &theme.colors;
        let list: &List = &self.wallpapers;
        crate::luna_controls::field(fb, list.rect, true);
        let rows = Rect::new(list.rect.x + 1, list.rect.y + 1, list.rect.w - 2, list.rect.h - 2);
        let mut area = Framebuffer::new(rows.w, rows.h, rgb(0xFFFFFF));
        let focused = self.focus == Part::List(Which::Wallpaper);
        for (i, name) in self.wallpaper_names.iter().enumerate() {
            let y = (i as i32 - list.top as i32) * ROW;
            if y + ROW <= 0 || y >= rows.h {
                continue;
            }
            let selected = i == list.sel;
            let art = match self.wallpaper_kinds.get(i) {
                Some(Kind::None) => NONE_ART,
                Some(Kind::Picture) => JPEG_ART,
                _ if selected && focused => BITMAP_SEL_ART,
                _ => BITMAP_ART,
            };
            area.draw_icon(&small_icon(&art), 4, y);
            let w = font.measure(name);
            let label = Rect::new(21, y, w + 4, ROW - 1);
            let ink = if selected && focused {
                area.fill(label, c.menu_highlight);
                c.menu_highlight_text
            } else if selected {
                area.fill(label, c.face);
                c.text
            } else {
                c.text
            };
            font.draw(&mut area, label.x + 2, y + 3, name, ink);
            if selected && focused && self.show_keys {
                focus_dots(&mut area, theme, label, (0, 0));
            }
        }
        fb.blit(&area, rows.x, rows.y);
        // More entries than rows (the person's pictures added): XP's scroll bar (`scroll::ScrollBar`'s
        // Luna dress) in the classic list's place (PROVISIONAL: XP's own list was not captured scrolled).
        if let Some(bar) = list.scroll() {
            let held = |b: super::Bar| self.pressed == Some(Part::Scroll(Which::Wallpaper, b));
            bar.paint(fb, c, list.top, held(super::Bar::Up), held(super::Bar::Down));
        }
    }

    /// The Position list's field: what is chosen, highlighted while it has the keyboard; grayed
    /// (EBEBE4 inside, the words A1A192) while (None) is chosen.
    fn paint_xp_position(&self, fb: &mut Framebuffer, theme: &Theme, font: &Font) {
        let c = &theme.colors;
        let enabled = self.enabled(Part::ShowList);
        let inner = crate::luna_controls::field(fb, POSITION, enabled);
        let item = Rect::new(inner.x + 1, inner.y + 1, inner.w - 2 - 16, inner.h - 2);
        let text = if self.shown.wallpaper.is_none() { Show::Center.label() } else { self.shown.show.label() };
        let focused = enabled && self.focus == Part::ShowList && self.drop.is_none();
        let ink = if !enabled {
            GRAYED
        } else if focused {
            fb.fill(item, c.menu_highlight);
            c.menu_highlight_text
        } else {
            c.text
        };
        font.draw(fb, item.x + 1, item.y + 1, text, ink);
        // XP's drop button fills the field's inside but its white line (the capture: 15 x 17).
        let button = Rect::new(inner.right() - 17, inner.y - 1, 17, inner.h + 2);
        crate::luna_controls::combo_button(fb, button, self.pressed == Some(Part::ShowList), enabled);
    }
}

/// The Color button, grayed: Luna's disabled push button with XP's desktop colour in its swatch and
/// the drop arrow after a line (XP drew it enabled in the capture: its grayed look is Bevel95's,
/// PROVISIONAL).
fn paint_color_button(fb: &mut Framebuffer) {
    crate::luna_controls::push_button_face(fb, COLOR, false, false);
    let swatch = Rect::new(COLOR.x + 6, COLOR.y + 5, COLOR.w - 26, COLOR.h - 10);
    fb.frame(swatch, GRAYED, GRAYED);
    fb.fill(swatch.inset(1, 1, 1, 1), DESKTOP);
    let line_x = COLOR.right() - 16;
    fb.fill(Rect::new(line_x, COLOR.y + 4, 1, COLOR.h - 8), GRAYED);
    for row in 0..3 {
        fb.hline(line_x + 4 + row, COLOR.y + 9 + row, 5 - 2 * row, GRAYED);
    }
}
