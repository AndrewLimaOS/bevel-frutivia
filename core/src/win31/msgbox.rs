//! Windows 3.1's message box (measured on the Exit Windows box, capture 12, and the save questions,
//! 91 and 97): the dialog frame, the caption in the System font, the icon (VGA.DRV's) at the left,
//! the text right of it in the System font, the buttons 70 x 23 centred in a row under them; the
//! first button the default with the keyboard.

use crate::fb::{Framebuffer, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::text::Fonts;
use crate::theme::Theme;

use super::controls::{ButtonState, push_button};
use super::frame::{self, Frame, Kind};
use super::{DEFAULT, Fonts31, art, draw_rows};

/// The icon of a message box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    None,
    Information,
    Exclamation,
    Question,
    Stop,
}

impl Icon {
    fn art(self) -> Option<&'static crate::art::Rows> {
        Some(match self {
            Icon::None => return None,
            Icon::Information => art!("win31/icon/information"),
            Icon::Exclamation => art!("win31/icon/exclamation"),
            Icon::Question => art!("win31/icon/question"),
            Icon::Stop => art!("win31/icon/stop"),
        })
    }
}

/// A button of a message box (its index).
pub type Part = usize;

/// The button's size.
pub const BUTTON: (i32, i32) = (70, 23);
/// From the client's left to the icon, and from its top.
const ICON_AT: (i32, i32) = (8, 8);
/// From the icon's right to the text (without an icon: from the client's left).
const TEXT_GAP: i32 = 12;
/// Right of the text.
const RIGHT: i32 = 14;
/// Between two buttons.
const BUTTON_GAP: i32 = 35;
/// From the client's top to the buttons' top.
const BUTTONS_Y: i32 = 49;
/// Under the buttons to the client's bottom.
const BELOW: i32 = 9;

/// A message box: its title, text, icon and buttons (`&` marks access keys).
#[derive(Clone, Debug)]
pub struct MessageBox {
    pub title: String,
    pub text: String,
    pub icon: Icon,
    pub buttons: Vec<String>,
    /// The one Esc gives (Cancel or No), if any.
    pub cancel: Option<usize>,
    focus: usize,
    pressed: Option<usize>,
    size: (i32, i32),
    active: bool,
    /// A dialog template's letters (MS Sans Serif 8 bold) instead of the System font.
    dialog_font: bool,
    /// A dialog template's own size.
    fixed: Option<(i32, i32)>,
}

impl MessageBox {
    pub fn new(title: &str, text: &str, icon: Icon, buttons: &[&str], cancel: Option<usize>) -> MessageBox {
        let mut m = MessageBox {
            title: title.to_string(),
            text: text.to_string(),
            icon,
            buttons: buttons.iter().map(|b| b.to_string()).collect(),
            cancel,
            focus: 0,
            pressed: None,
            size: (0, 0),
            active: true,
            dialog_font: false,
            fixed: None,
        };
        m.lay();
        m
    }

    /// 3.1's Exit Windows box (Program Manager's File > Exit Windows...): "This will end your Windows
    /// session." with OK and Cancel (Bevel95's words, honest about what it does: see
    /// `progman::EXIT_TEXT`).
    pub fn exit_windows(text: &str) -> MessageBox {
        // Program Manager's own dialog template: its letters MS Sans Serif 8 bold (3.1 drew a
        // template's named font bold), its size the template's (capture 12).
        let mut m = MessageBox::new("Exit Windows", text, Icon::Information, &["OK", "Cancel"], Some(1));
        m.dialog_font = true;
        m.fixed = Some((290, 110));
        m.lay();
        m
    }

    fn fonts() -> Fonts31<'static> {
        Fonts31::stored()
    }

    /// The letters of the text and the buttons: the System font (a message box), or a dialog
    /// template's MS Sans Serif 8 bold.
    fn font(&self) -> &'static crate::text::Font {
        if self.dialog_font { crate::text::ms_sans_serif_bold() } else { Self::fonts().system }
    }

    fn lay(&mut self) {
        if let Some(size) = self.fixed {
            self.size = size;
            return;
        }
        let font = self.font();
        let lines: Vec<&str> = self.text.lines().collect();
        let text_w = lines.iter().map(|l| font.measure(l)).max().unwrap_or(0);
        let text_h = lines.len() as i32 * font.height;
        let left = if self.icon == Icon::None { ICON_AT.0 } else { ICON_AT.0 + 32 + TEXT_GAP };
        let n = self.buttons.len() as i32;
        let buttons_w = n * BUTTON.0 + (n - 1).max(0) * BUTTON_GAP;
        let client_w = (left + text_w + RIGHT).max(buttons_w + 2 * 24);
        let body_h = text_h.max(if self.icon == Icon::None { 0 } else { 32 });
        let buttons_y = BUTTONS_Y.max(ICON_AT.1 + body_h + 9);
        let client_h = buttons_y + BUTTON.1 + BELOW;
        self.size = (client_w + 12, client_h + 24 + 5);
    }

    fn client(&self) -> Rect {
        frame::layout(Kind::Dialog, Rect::new(0, 0, self.size.0, self.size.1), frame::Buttons::default(), false).client
    }

    fn button_rect(&self, i: usize) -> Rect {
        let c = self.client();
        let n = self.buttons.len() as i32;
        let total = n * BUTTON.0 + (n - 1).max(0) * BUTTON_GAP;
        let x = c.x + (c.w - total + 1) / 2 + i as i32 * (BUTTON.0 + BUTTON_GAP);
        let body_h = (self.text.lines().count() as i32 * self.font().height).max(if self.icon == Icon::None { 0 } else { 32 });
        let y = c.y + BUTTONS_Y.max(ICON_AT.1 + body_h + 9);
        Rect::new(x, y, BUTTON.0, BUTTON.1)
    }

    /// Where the window goes on a screen `w` x `h` (1x pixels): its middle.
    pub fn centred(&self, w: i32, h: i32) -> (i32, i32) {
        ((w - self.size.0) / 2, (h - self.size.1) / 2)
    }
}

impl Form for MessageBox {
    type Part = Part;

    fn title(&self) -> &str {
        &self.title
    }

    fn size(&self) -> (i32, i32) {
        self.size
    }

    fn layout(&mut self, _fonts: &Fonts) {
        self.lay();
    }

    fn paint(&self, fb: &mut Framebuffer, _theme: &Theme, _fonts: &Fonts) {
        let f = Self::fonts();
        let r = Rect::new(0, 0, self.size.0, self.size.1);
        frame::paint(fb, r, &Frame { kind: Kind::Dialog, title: &self.title, active: self.active, buttons: Default::default(), menu: false }, &DEFAULT, f.system);
        let c = self.client();
        let mut tx = c.x + ICON_AT.0;
        if let Some(icon) = self.icon.art() {
            draw_rows(fb, icon, c.x + ICON_AT.0, c.y + ICON_AT.1);
            tx += 32 + TEXT_GAP;
        }
        let font = self.font();
        let lines: Vec<&str> = self.text.lines().collect();
        // One line stands 8 below the icon's top (capture 12); several start there too.
        let ty = c.y + ICON_AT.1 + if self.icon == Icon::None { 0 } else { 8 };
        for (k, line) in lines.iter().enumerate() {
            font.draw(fb, tx, ty + k as i32 * font.height, line, DEFAULT.window_text);
        }
        for (i, label) in self.buttons.iter().enumerate() {
            let st = ButtonState { default: i == self.focus, pressed: self.pressed == Some(i), focused: i == self.focus, disabled: false };
            push_button(fb, self.button_rect(i), label, st, &DEFAULT, font);
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        (0..self.buttons.len()).find(|&i| self.button_rect(i).contains(x, y))
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        (part < self.buttons.len()).then(|| self.button_rect(part))
    }

    fn enabled(&self, _part: Part) -> bool {
        true
    }

    fn focus(&self) -> Part {
        self.focus
    }

    fn set_focus(&mut self, part: Part) {
        if part < self.buttons.len() {
            self.focus = part;
        }
    }

    fn tab_stops(&self) -> Vec<Part> {
        (0..self.buttons.len()).collect()
    }

    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }

    fn show_keys(&mut self) {}

    fn enter(&self) -> Part {
        self.focus
    }

    fn escape(&self) -> Part {
        self.cancel.unwrap_or(self.focus)
    }

    fn key(&mut self, key: Key, _mods: Mods) -> Option<Vec<Effect<Part>>> {
        // 3.1's message boxes move the focus with the arrow keys as with Tab.
        let n = self.buttons.len();
        match key {
            Key::Left | Key::Up => self.focus = (self.focus + n - 1) % n,
            Key::Right | Key::Down => self.focus = (self.focus + 1) % n,
            _ => return None,
        }
        Some(Vec::new())
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        let ch = ch.to_ascii_lowercase();
        let hit = self.buttons.iter().position(|b| {
            let (text, key) = crate::text::split_access_key(b);
            key.and_then(|k| text.chars().nth(k)).is_some_and(|c| c.to_ascii_lowercase() == ch)
        });
        hit.map(|i| vec![Effect::Activate(i)]).unwrap_or_default()
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        vec![Effect::Activate(self.focus)]
    }

    fn press(&mut self, part: Option<Part>, _x: i32, _y: i32) -> Press<Part> {
        match part {
            Some(p) => {
                self.focus = p;
                Press::Hold(p)
            }
            None => Press::Nothing,
        }
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_exit_windows_box_has_its_measured_size() {
        let m = MessageBox::exit_windows("This will end your Windows session.");
        // Capture 12: the window 290 x 110, OK at 58,73 and Cancel at 163,73 inside it.
        assert_eq!(m.size(), (290, 110));
        assert_eq!(m.button_rect(0), Rect::new(58, 73, 70, 23));
        assert_eq!(m.button_rect(1), Rect::new(163, 73, 70, 23));
    }
}
