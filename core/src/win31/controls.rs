//! Windows 3.1's controls as its dialogs drew them (measured on the Exit Windows box, the Task List,
//! Run and Setup's dialogs; docs/theme-spec.md): push buttons, check boxes and option buttons
//! (VGA.DRV's pictures), edit fields, list boxes and scroll bars. A dialog's own letters are MS Sans
//! Serif 8 bold where its template names a font (3.1 drew such dialogs bold: the Task List, Run),
//! else the System font (message boxes, Exit Windows).

use crate::fb::{Framebuffer, Rect};
use crate::text::Font;

use super::{BLACK, Scheme, WHITE, art, draw_label, draw_rows, draw_rows_part, focus_rect};

/// How a push button shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonState {
    /// The default button (Enter): a second black outline.
    pub default: bool,
    /// Held down.
    pub pressed: bool,
    /// Has the keyboard: the dotted rectangle round its label.
    pub focused: bool,
    pub disabled: bool,
}

/// A push button: a black outline with its corners cut (doubled inside for the default button),
/// 2 pixels of white light at the top and left and 2 of gray shadow at the bottom and right (held
/// down: one gray line at the top and left, the label a pixel lower and to the right).
pub fn push_button(fb: &mut Framebuffer, r: Rect, label: &str, st: ButtonState, s: &Scheme, font: &Font) {
    let (x0, y0, x1, y1) = (r.x, r.y, r.right() - 1, r.bottom() - 1);
    fb.hline(x0 + 1, y0, r.w - 2, BLACK);
    fb.hline(x0 + 1, y1, r.w - 2, BLACK);
    fb.vline(x0, y0 + 1, r.h - 2, BLACK);
    fb.vline(x1, y0 + 1, r.h - 2, BLACK);
    let inner = if st.default {
        super::outline(fb, r.inset(1, 1, 1, 1), BLACK);
        r.inset(2, 2, 2, 2)
    } else {
        r.inset(1, 1, 1, 1)
    };
    fb.fill(inner, s.button_face);
    if st.pressed {
        fb.hline(inner.x, inner.y, inner.w, s.button_shadow);
        fb.vline(inner.x, inner.y, inner.h, s.button_shadow);
    } else {
        for k in 0..2 {
            fb.hline(inner.x, inner.y + k, inner.w, s.button_highlight);
            fb.vline(inner.x + k, inner.y, inner.h, s.button_highlight);
        }
        for k in 0..2 {
            fb.hline(inner.x + k, inner.bottom() - 1 - k, inner.w - k, s.button_shadow);
            fb.vline(inner.right() - 1 - k, inner.y + k, inner.h - k, s.button_shadow);
        }
    }
    let w = super::label_width(font, label);
    let shift = i32::from(st.pressed);
    // Fitted on seven buttons of the Exit Windows box and the Task List: every one exact.
    let tx = r.x + (r.w - w - 3) / 2 + shift;
    let ty = r.y + (r.h - font.height) / 2 + shift;
    let color = if st.disabled { s.gray_text } else { s.button_text };
    draw_label(fb, font, tx, ty, label, color, true);
    if st.focused {
        focus_rect(fb, Rect::new(tx - 3, ty - 1, w + 6, font.height + 2), s.button_shadow);
    }
}

/// A check box's or option button's look: (checked, held down).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    pub checked: bool,
    pub pressed: bool,
}

/// VGA.DRV's check boxes and option buttons: a sheet of 4 x 3 pictures 14 x 13 (unchecked, checked,
/// held, held and checked; check boxes, option buttons, three-state boxes).
fn mark_cell(row: i32, m: Mark) -> Rect {
    let col = i32::from(m.checked) + 2 * i32::from(m.pressed);
    Rect::new(col * 14, row * 13, 13, 13)
}

/// A check box with its label right of it (the label's cell 3 rows higher than the box's top).
#[allow(clippy::too_many_arguments)]
pub fn check_box(fb: &mut Framebuffer, x: i32, y: i32, label: &str, m: Mark, focused: bool, s: &Scheme, font: &Font) {
    draw_rows_part(fb, art!("win31/check-boxes"), mark_cell(0, m), x, y);
    mark_label(fb, x, y, label, focused, s, font);
}

/// An option button with its label.
#[allow(clippy::too_many_arguments)]
pub fn option_button(fb: &mut Framebuffer, x: i32, y: i32, label: &str, m: Mark, focused: bool, s: &Scheme, font: &Font) {
    draw_rows_part(fb, art!("win31/check-boxes"), mark_cell(1, m), x, y);
    mark_label(fb, x, y, label, focused, s, font);
}

fn mark_label(fb: &mut Framebuffer, x: i32, y: i32, label: &str, focused: bool, s: &Scheme, font: &Font) {
    // Run's "Run Minimized" (capture 30b): the letters 18 right of the box, a row under its top.
    let tx = x + 13 + 5;
    let ty = y + (13 - font.height) / 2 + 1;
    draw_label(fb, font, tx, ty, label, s.window_text, true);
    if focused {
        let w = super::label_width(font, label);
        focus_rect(fb, Rect::new(tx - 1, ty, w + 2, font.height), s.button_shadow);
    }
}

/// An edit field: a 1-pixel black border, white inside, the text 2 in from the border.
pub fn edit_field(fb: &mut Framebuffer, r: Rect, text: &str, s: &Scheme, font: &Font) {
    fb.fill(r, s.window);
    super::outline(fb, r, BLACK);
    font.draw(fb, r.x + 3, r.y + (r.h - font.height) / 2, text, s.window_text);
}

/// The width of a vertical scroll bar (both black edges counted).
pub const SCROLL_W: i32 = 17;

/// A vertical scroll bar in `r` (17 wide): its arrows (VGA.DRV's, gray when nothing scrolls), the
/// silver track and the thumb (a raised box like the arrows' face) where `thumb` says (its top, from
/// the track's top; `None`: no thumb). `pressed`: 0 the up arrow, 1 the down arrow.
pub fn vscroll(fb: &mut Framebuffer, r: Rect, thumb: Option<i32>, pressed: Option<u8>, s: &Scheme) {
    let enabled = thumb.is_some();
    let up = match (enabled, pressed) {
        (false, _) => art!("win31/up-gray"),
        (true, Some(0)) => art!("win31/up-down"),
        _ => art!("win31/up"),
    };
    let down = match (enabled, pressed) {
        (false, _) => art!("win31/down-gray"),
        (true, Some(1)) => art!("win31/down-down"),
        _ => art!("win31/down"),
    };
    let track = Rect::new(r.x, r.y + SCROLL_W - 1, r.w, r.h - 2 * (SCROLL_W - 1));
    fb.fill(track, s.scrollbar);
    fb.vline(r.x, r.y, r.h, BLACK);
    fb.vline(r.right() - 1, r.y, r.h, BLACK);
    draw_rows(fb, up, r.x, r.y);
    draw_rows(fb, down, r.x, r.bottom() - SCROLL_W);
    if let Some(t) = thumb {
        thumb_box(fb, Rect::new(r.x, track.y + t, SCROLL_W, SCROLL_W), s);
    }
}

/// A horizontal scroll bar in `r` (17 high): VGA.DRV's left and right arrows, the silver track and
/// the thumb at `thumb` from the track's left (`None`: grayed arrows, no thumb).
pub fn hscroll(fb: &mut Framebuffer, r: Rect, thumb: Option<i32>, s: &Scheme) {
    let enabled = thumb.is_some();
    let (left, right) = if enabled { (art!("win31/left"), art!("win31/right")) } else { (art!("win31/left-gray"), art!("win31/right-gray")) };
    let track = Rect::new(r.x + SCROLL_W - 1, r.y, r.w - 2 * (SCROLL_W - 1), r.h);
    fb.fill(track, s.scrollbar);
    fb.hline(r.x, r.y, r.w, BLACK);
    fb.hline(r.x, r.bottom() - 1, r.w, BLACK);
    draw_rows(fb, left, r.x, r.y);
    draw_rows(fb, right, r.right() - SCROLL_W, r.y);
    if let Some(t) = thumb {
        thumb_box(fb, Rect::new(track.x + t, r.y, SCROLL_W, SCROLL_W), s);
    }
}

/// The thumb: black edges, one white line at the top and left, two gray at the bottom and right.
fn thumb_box(fb: &mut Framebuffer, r: Rect, s: &Scheme) {
    fb.fill(r, s.button_face);
    super::outline(fb, r, BLACK);
    let i = r.inset(1, 1, 1, 1);
    fb.hline(i.x, i.y, i.w - 1, WHITE);
    fb.vline(i.x, i.y, i.h - 1, WHITE);
    for k in 0..2 {
        fb.hline(i.x + k, i.bottom() - 1 - k, i.w - k, s.button_shadow);
        fb.vline(i.right() - 1 - k, i.y + k, i.h - k, s.button_shadow);
    }
}

/// The thumb's travel in a scroll bar `h` high (from the track's top).
pub fn thumb_travel(h: i32) -> i32 {
    (h - 2 * (SCROLL_W - 1) - SCROLL_W).max(0)
}

/// A list box in `r` (its 1-pixel black border included): `rows` from `first` on, each `row_h`
/// high, `selected` navy with white letters, the dotted focus rectangle on it (by palette
/// inversion, as 3.1 drew it: yellow dots over navy); a scroll bar at the right when the rows do not
/// fit (and always, gray, when `always_bar`).
#[allow(clippy::too_many_arguments)]
pub fn list_box(
    fb: &mut Framebuffer,
    r: Rect,
    rows: &[String],
    first: usize,
    selected: Option<usize>,
    focused: bool,
    row_h: i32,
    s: &Scheme,
    font: &Font,
) {
    fb.fill(r, s.window);
    super::outline(fb, r, BLACK);
    let inside = r.inset(1, 1, 1, 1);
    let fits = (inside.h / row_h).max(1) as usize;
    let bar = rows.len() > fits;
    let text_w = if bar { inside.w - SCROLL_W + 1 } else { inside.w };
    for (k, text) in rows.iter().enumerate().skip(first).take(fits) {
        let y = inside.y + (k - first) as i32 * row_h;
        let row = Rect::new(inside.x, y, text_w, row_h);
        let on = selected == Some(k);
        if on {
            fb.fill(row, s.highlight);
        }
        let shown = font.elide(text, text_w - 4);
        font.draw(fb, row.x + 2, y + (row_h - font.height) / 2, &shown, if on { s.highlight_text } else { s.window_text });
        if on && focused {
            invert_dots(fb, row);
        }
    }
    if bar {
        let track = r.h;
        let max_first = rows.len() - fits;
        let travel = thumb_travel(track);
        let t = if max_first == 0 { 0 } else { (first.min(max_first) as i32 * travel) / max_first as i32 };
        vscroll(fb, Rect::new(r.right() - SCROLL_W, r.y, SCROLL_W, r.h), Some(t), None, s);
    }
}

/// The focus rectangle by palette inversion (3.1's XOR on a 16-color screen: palette entry i
/// becomes 15 - i): every other pixel of `r`'s outline, the corners as DrawFocusRect left them.
fn invert_dots(fb: &mut Framebuffer, r: Rect) {
    let mut dots = Framebuffer::new(fb.width, fb.height, 0);
    focus_rect(&mut dots, r, 1);
    for (i, &d) in dots.pixels.iter().enumerate() {
        if d == 1 {
            let p = fb.pixels[i];
            fb.pixels[i] = crate::colors16::invert(crate::theme::Era::Win95, p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win31::{DEFAULT, system};

    #[test]
    fn a_push_buttons_corners_are_cut() {
        let mut fb = Framebuffer::new(80, 30, WHITE);
        push_button(&mut fb, Rect::new(5, 3, 70, 23), "OK", ButtonState { default: true, focused: true, ..Default::default() }, &DEFAULT, system());
        assert_eq!(fb.get(5, 3), WHITE, "the corner cut");
        assert_eq!(fb.get(6, 3), BLACK);
        assert_eq!(fb.get(5, 4), BLACK);
        assert_eq!(fb.get(6, 4), BLACK, "the default's second outline");
        assert_eq!(fb.get(7, 5), WHITE, "the light");
        assert_eq!(fb.get(72, 23), crate::win31::GRAY, "the shadow");
    }
}
