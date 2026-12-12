//! Windows 3.1's window frames, captions and menu bars (measured on the 3.1 Reference PC: Program
//! Manager and its group windows, the Exit Windows box, the Task List; docs/theme-spec.md).
//!
//! - A sizable window: 1 black, 2 of the border color, 1 black (4 in all), the black ticks across
//!   the border 22 from each corner; the caption 18 rows with a black line under it; the system-menu
//!   box 18 wide with a black line right of it; minimize and maximize 19 x 18 each (VGA.DRV's
//!   bitmaps, a black column at their left); the title in the System font centred over what is left.
//! - A dialog's frame: 1 black, then the caption color 4 wide (3 at the top), then a 1-pixel white
//!   line round the inside; the caption 18 rows and its black line; the inside white.
//! - The menu bar: 18 rows and a black line, each title its letters' width plus 8 on both sides.

use crate::fb::{Framebuffer, Rect};
use crate::text::Font;

use super::{BLACK, Scheme, WHITE, art, draw_label, draw_rows, draw_rows_part};

/// The kinds of frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A top-level window with a sizing border (Program Manager, a program's window).
    Sizable,
    /// A group window inside Program Manager: the same frame, the child's system-menu bar.
    Child,
    /// A dialog box or message box.
    Dialog,
}

/// The sizing border's width (all four sides).
pub const SIZABLE: i32 = 4;
/// The caption's height (without its black line).
pub const CAPTION_H: i32 = 18;
/// The menu bar's height (without its black line).
pub const MENU_H: i32 = 18;
/// Minimize and maximize, each with its black column at the left.
pub const BUTTON_W: i32 = 19;

/// A caption button's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons {
    pub minimize: bool,
    pub maximize: bool,
    /// Maximized: the maximize button shows Restore.
    pub maximized: bool,
    /// Which one is held down.
    pub pressed: Option<Button>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    SystemBox,
    Minimize,
    Maximize,
}

/// Where a frame's parts are, in the coordinates of the window's rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub caption: Rect,
    pub system_box: Rect,
    pub minimize: Option<Rect>,
    pub maximize: Option<Rect>,
    pub menu_bar: Option<Rect>,
    /// The inside (below the caption's or the menu bar's black line).
    pub client: Rect,
}

/// The frame's parts for a window `r`.
pub fn layout(kind: Kind, r: Rect, buttons: Buttons, menu: bool) -> Layout {
    let (left, top, right, bottom) = match kind {
        Kind::Sizable | Kind::Child => (SIZABLE, SIZABLE, SIZABLE, SIZABLE),
        // 1 black, 4 (3 at the top) of the caption color, 1 white.
        Kind::Dialog => (6, 5, 6, 5),
    };
    let caption = Rect::new(r.x + left, r.y + top, r.w - left - right, CAPTION_H);
    let system_box = Rect::new(caption.x, caption.y, 18, CAPTION_H);
    let mut x = caption.right();
    let maximize = buttons.maximize.then(|| {
        x -= BUTTON_W;
        Rect::new(x, caption.y, BUTTON_W, CAPTION_H)
    });
    let minimize = buttons.minimize.then(|| {
        x -= BUTTON_W;
        Rect::new(x, caption.y, BUTTON_W, CAPTION_H)
    });
    let below = caption.bottom() + 1;
    let menu_bar = menu.then(|| Rect::new(caption.x, below, caption.w, MENU_H));
    let client_y = if menu { below + MENU_H + 1 } else { below };
    let client = Rect::new(caption.x, client_y, caption.w, r.bottom() - bottom - client_y);
    Layout { caption, system_box, minimize, maximize, menu_bar, client }
}

/// What the frame shows.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub kind: Kind,
    pub title: &'a str,
    pub active: bool,
    pub buttons: Buttons,
    pub menu: bool,
}

/// Paints the frame of a window `r` (its inside left as it is for the caller; a dialog's inside is
/// filled white).
pub fn paint(fb: &mut Framebuffer, r: Rect, f: &Frame, s: &Scheme, font: &Font) -> Layout {
    let l = layout(f.kind, r, f.buttons, f.menu);
    let title_color = if f.active { s.active_title } else { s.inactive_title };
    match f.kind {
        Kind::Sizable | Kind::Child => {
            let border = if f.active { s.active_border } else { s.inactive_border };
            fb.fill(r, border);
            super::outline(fb, r, s.window_frame);
            super::outline(fb, r.inset(3, 3, 3, 3), s.window_frame);
            // The ticks across the border, 22 from each corner.
            let (x0, y0, x1, y1) = (r.x, r.y, r.right() - 1, r.bottom() - 1);
            for x in [x0 + 22, x1 - 22] {
                fb.vline(x, y0 + 1, 2, s.window_frame);
                fb.vline(x, y1 - 2, 2, s.window_frame);
            }
            for y in [y0 + 22, y1 - 22] {
                fb.hline(x0 + 1, y, 2, s.window_frame);
                fb.hline(x1 - 2, y, 2, s.window_frame);
            }
        }
        Kind::Dialog => {
            fb.fill(r, title_color);
            super::outline(fb, r, s.window_frame);
            // The white line round the inside, the inside white.
            fb.fill(r.inset(5, 4, 5, 5), WHITE);
        }
    }
    // The caption, its black line, the system-menu box and its line.
    fb.fill(l.caption, title_color);
    fb.hline(l.caption.x, l.caption.bottom(), l.caption.w, BLACK);
    let close = art!("win31/close");
    let half = if f.kind == Kind::Child { 18 } else { 0 };
    draw_rows_part(fb, close, Rect::new(half, 0, 18, CAPTION_H), l.system_box.x, l.system_box.y);
    if f.buttons.pressed == Some(Button::SystemBox) {
        // 3.1 shows the box inverted while its menu is open.
        super::invert(fb, l.system_box);
    }
    fb.vline(l.system_box.right(), l.caption.y, CAPTION_H, BLACK);
    let mut title_right = l.caption.right();
    for (rect, which) in [(l.minimize, Button::Minimize), (l.maximize, Button::Maximize)] {
        let Some(rect) = rect else { continue };
        title_right = title_right.min(rect.x);
        let down = f.buttons.pressed == Some(which);
        let picture = match (which, f.buttons.maximized, down) {
            (Button::Minimize, _, false) => art!("win31/reduce"),
            (Button::Minimize, _, true) => art!("win31/reduce-down"),
            (_, false, false) => art!("win31/zoom"),
            (_, false, true) => art!("win31/zoom-down"),
            (_, true, false) => art!("win31/restore"),
            (_, true, true) => art!("win31/restore-down"),
        };
        draw_rows(fb, picture, rect.x, rect.y);
    }
    // The title, centred between the system-menu box's line and the buttons.
    let left = l.system_box.right() + 1;
    let room = title_right - left;
    let shown = font.elide(f.title, room);
    let w = font.measure(&shown);
    let text_color = if f.active { s.title_text } else { s.inactive_title_text };
    font.draw(fb, left + (room - w) / 2, l.caption.y + 1, &shown, text_color);
    if let Some(bar) = l.menu_bar {
        fb.fill(bar, s.menu);
        fb.hline(bar.x, bar.bottom(), bar.w, BLACK);
    }
    l
}

/// Where a menu bar's titles go: side by side from its left, each its letters plus 8 on both sides,
/// rounded to whole 8-pixel steps (the System font's average letter; Program Manager's titles are
/// 40, 64, 72 and 48 wide for letters 24, 50, 52 and 30 wide: captures 03 to 06).
pub fn menu_titles(font: &Font, bar: Rect, titles: &[&str]) -> Vec<Rect> {
    let mut x = bar.x;
    titles
        .iter()
        .map(|t| {
            let w = (super::label_width(font, t) + 16 + 4) / 8 * 8;
            let r = Rect::new(x, bar.y, w, bar.h);
            x += w;
            r
        })
        .collect()
}

/// Paints a menu bar's titles; `chosen`: the one whose menu is open or that the keyboard chose
/// (navy, white letters); `grayed`: titles drawn gray.
pub fn paint_menu_titles(fb: &mut Framebuffer, s: &Scheme, font: &Font, titles: &[&str], rects: &[Rect], chosen: Option<usize>) {
    for (i, (t, r)) in titles.iter().zip(rects).enumerate() {
        let on = chosen == Some(i);
        if on {
            fb.fill(*r, s.highlight);
        }
        draw_label(fb, font, r.x + 8, r.y, t, if on { s.highlight_text } else { s.menu_text }, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_managers_frame_is_where_the_capture_has_it() {
        // Program Manager at first start: the window 68..579 x 48..382.
        let r = Rect::new(68, 48, 512, 335);
        let l = layout(Kind::Sizable, r, Buttons { minimize: true, maximize: true, ..Default::default() }, true);
        assert_eq!(l.caption, Rect::new(72, 52, 504, 18));
        assert_eq!(l.system_box.right(), 90);
        assert_eq!(l.minimize.unwrap().x, 538);
        assert_eq!(l.maximize.unwrap().x, 557);
        assert_eq!(l.menu_bar.unwrap(), Rect::new(72, 71, 504, 18));
        assert_eq!(l.client.y, 90);
    }

    #[test]
    fn a_dialogs_caption_is_where_the_capture_has_it() {
        // Exit Windows: the window 175..464 x 185..294; its caption 181..458 x 190..207.
        let l = layout(Kind::Dialog, Rect::new(175, 185, 290, 110), Buttons::default(), false);
        assert_eq!(l.caption, Rect::new(181, 190, 278, 18));
        assert_eq!(l.client.y, 209);
    }
}
