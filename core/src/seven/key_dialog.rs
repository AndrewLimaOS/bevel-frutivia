//! Windows 7's "Connect to a Network", which Connect in the network flyout opens for a secured
//! network without a profile: "Type the network security key", the Security key box, "Hide
//! characters" (ticked: the key shown as dots), OK (grey while the box is empty) and Cancel. A WPA
//! network's key must be 8 to 63 characters or 64 hexadecimal digits (`passphrase_key_type`): any
//! other is refused at OK with a line under the box (`KEY_REFUSED`, PROVISIONAL words). OK turns it into "Connecting to <name> . . ." with Cancel alone; a failure
//! into "Windows was unable to connect to <name>" with Close; a success closes it.
//!
//!
//! The key passes through and is not kept: the box is a `Secret` (no Undo, no Cut nor Copy, hidden
//! or shown, wiped when dropped, painted from its length when hidden), which OK's host moves out
//! (`take`), leaving the box empty.
//!
//! From Windows 7's own files (copied from the contributor's VM, 2026-12-10): the words from VAN.dll.mui (4030,
//! the title), wlandlg.dll.mui (260, its dialog 301: "&Security key:" at 10, 10, the box at 70, 10,
//! 119 x 14, "&Hide characters" at 70, 25 in a 226 x 55 page) and WLanConn.dll.mui (1001, 1006,
//! 1000, 1005), laid out in dialog units of Segoe UI 9 pt; the frame and the controls are Windows
//! 7's (`aero_controls`).
//!
//! PROVISIONAL: never seen whole (the contributor's VM has no Wi-Fi adapter, so Windows 7 never showed it): the
//! page's place under the instruction, the margins (7 dialog units), the command area (Windows 7's
//! dialogs' F0F0F0 band, OK and Cancel 50 x 14 units, 4 apart), the main instruction (Segoe UI
//! 12 pt in 003399 as Windows 7's task dialogs; the 15-pixel letters stand in for 16), the box's
//! border colours, the dialog's own "Hide characters" ticked at first. Left out: the progress bar
//! under "Connecting to" and the "Troubleshoot problems" link after a failure (Windows 11 has no
//! Windows 7 troubleshooter); the USB flash drive line (wlandlg 270).

use crate::aero_controls::{self, Glass};
use crate::fb::{Framebuffer, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::secret::Secret;
use crate::text::{Font, Fonts};
use crate::theme::Theme;

pub const TITLE: &str = "Connect to a Network";
const INSTRUCTION: &str = "Type the network security key";
const KEY_LABEL: &str = "&Security key:";
const HIDE: &str = "&Hide characters";
/// The main instruction's colour (Windows 7's task dialogs' MainInstruction).
const INSTRUCTION_INK: u32 = 0xFF00_3399;
/// The command area under the page and its top line.
const COMMANDS: u32 = 0xFFF0_F0F0;
const COMMANDS_LINE: u32 = 0xFFDF_DFDF;
/// The box's border: top, sides, bottom; at rest and with the keyboard or the pointer.
const BOX_REST: [u32; 3] = [0xFFAB_ADB3, 0xFFE2_E3EA, 0xFFE3_E9EF];
const BOX_LIT: [u32; 3] = [0xFF3D_7BAD, 0xFFA4_C9E3, 0xFFB7_D9ED];
/// A WPA key's limit (63 characters, 64 in hex), as Windows' box let in.
const KEY_LIMIT: usize = 64;
/// Said under the box when OK is pressed with a key a WPA network cannot take. PROVISIONAL words:
/// Windows 7's own are not among the files copied (wlandlg.dll.mui's strings were not read for it).
pub const KEY_REFUSED: &str = "The key must be 8 to 63 characters, or 64 hex digits.";
/// The same for WPA3 (no hexadecimal key). PROVISIONAL, as above.
pub const KEY_REFUSED_WPA3: &str = "The key must be 8 to 63 characters.";

/// The profile's key type for a key typed for a network whose key is a passphrase (WPA, WPA2 and,
/// without `hex_allowed`, WPA3 personal): "networkKey" for exactly 64 hexadecimal digits (the
/// pre-shared key itself), "passPhrase" for 8 to 63 characters; `None`: refused (Windows' rule for
/// these networks; anything else would only fail later).
pub fn passphrase_key_type(key: &str, hex_allowed: bool) -> Option<&'static str> {
    let n = key.chars().count();
    if hex_allowed && n == 64 && key.chars().all(|c| c.is_ascii_hexdigit()) {
        Some("networkKey")
    } else if (8..=63).contains(&n) {
        Some("passPhrase")
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Field,
    Hide,
    Ok,
    Cancel,
    Close,
}

/// Where the dialog stands in its connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Key,
    Connecting,
    Failed,
}

/// The dialog: the network's name, the key typed, the box's state.
pub struct KeyDialog {
    pub ssid: String,
    pub key: Secret,
    pub hide: bool,
    pub stage: Stage,
    pub glass: Glass,
    /// The network's key is a passphrase (`Some(hex allowed)`: `passphrase_key_type`), checked at
    /// OK; `None`: not checked here (WEP: Windows answers).
    pub passphrase: Option<bool>,
    /// OK was pressed with a key the network cannot take (`KEY_REFUSED` shows under the box).
    pub refused: bool,
    focus: Part,
    pressed: Option<Part>,
    keys: bool,
    l: Laid,
}

/// The places, in the window's pixels at 1x.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Laid {
    pub size: (i32, i32),
    pub instruction: (i32, i32),
    pub label: (i32, i32),
    pub field: Rect,
    pub hide: Rect,
    /// Where `KEY_REFUSED` stands: under "Hide characters", from the label's column (PROVISIONAL).
    pub note: (i32, i32),
    pub commands: i32,
    pub ok: Rect,
    pub cancel: Rect,
}

/// Dialog units of `font` (GdiGetCharDimensions' average width and the font's height): x, y.
fn units(font: &Font) -> (i32, i32) {
    let avg = (font.measure("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ") / 26 + 1) / 2;
    (avg, font.height)
}

/// The dialog laid out in dialog units of `font` (Segoe UI 9 pt) round the 226 x 55 page.
pub fn layout(font: &Font, big: &Font) -> Laid {
    let (bx, by) = units(font);
    let x = |n: i32| (n * bx + 2) / 4;
    let y = |n: i32| (n * by + 4) / 8;
    let c = aero_controls::client(0, 0);
    let (left, top) = (c.x + x(7), c.y + y(7));
    let page = (left, top + big.height + y(7));
    let at = |px: i32, py: i32| (page.0 + x(px), page.1 + y(py));
    let field = at(70, 10);
    let hide = at(70, 25);
    let commands = page.1 + y(55);
    let w = left + x(226) + x(7) + aero_controls::BORDER;
    let button = |k: i32| Rect::new(w - aero_controls::BORDER - x(7) - x(50) - k * (x(50) + x(4)), commands + y(7), x(50), y(14));
    let label = at(10, 10);
    Laid {
        size: (w, commands + y(7) + y(14) + y(7) + aero_controls::BORDER),
        instruction: (left, top),
        label: (label.0, label.1 + (y(14) - font.height) / 2),
        field: Rect::new(field.0, field.1, x(119), y(14)),
        hide: Rect::new(hide.0, hide.1, 16 + font.measure_label(HIDE), y(10)),
        note: at(10, 40),
        commands,
        ok: button(1),
        cancel: button(0),
    }
}

impl KeyDialog {
    pub fn new(ssid: &str, glass: Glass) -> KeyDialog {
        KeyDialog {
            ssid: ssid.to_string(),
            key: Secret::new(KEY_LIMIT),
            hide: true,
            stage: Stage::Key,
            glass,
            passphrase: None,
            refused: false,
            focus: Part::Field,
            pressed: None,
            keys: false,
            l: Laid::default(),
        }
    }

    /// Whether the key typed may go to the network (`passphrase`): a check at OK, which refuses
    /// any other (`refused`).
    pub fn key_fits(&self) -> bool {
        self.passphrase.is_none_or(|hex| passphrase_key_type(self.key.expose(), hex).is_some())
    }

    fn instruction(&self) -> String {
        match self.stage {
            Stage::Key => INSTRUCTION.to_string(),
            Stage::Connecting => format!("Connecting to {} . . .", self.ssid),
            Stage::Failed => format!("Windows was unable to connect to {}", self.ssid),
        }
    }

    /// The buttons this stage shows, right to left: (part, label).
    fn buttons(&self) -> Vec<(Part, Rect, &'static str)> {
        match self.stage {
            Stage::Key => vec![(Part::Cancel, self.l.cancel, "Cancel"), (Part::Ok, self.l.ok, "OK")],
            Stage::Connecting => vec![(Part::Cancel, self.l.cancel, "Cancel")],
            Stage::Failed => vec![(Part::Close, self.l.cancel, "C&lose")],
        }
    }

    fn font() -> &'static Font {
        crate::text::segoe(12, false)
    }
}

impl Form for KeyDialog {
    type Part = Part;

    fn title(&self) -> &str {
        TITLE
    }
    fn size(&self) -> (i32, i32) {
        self.l.size
    }
    fn layout(&mut self, _: &Fonts) {
        self.l = layout(Self::font(), crate::text::segoe(16, false));
        // `aero_controls::frame` reads the glass under every pixel of the window: a one-colour glass
        // (the host's, 1 x 1) is spread to the window's size.
        let (w, h) = self.l.size;
        if (self.glass.glass.width, self.glass.glass.height) != (w, h) {
            self.glass.glass = Framebuffer::new(w, h, self.glass.glass.get(0, 0));
        }
    }
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, _: &Fonts) {
        let (font, l) = (Self::font(), &self.l);
        let (w, h) = l.size;
        let client = aero_controls::client(w, h);
        fb.fill(client, aero_controls::BODY);
        fb.fill(Rect::new(client.x, l.commands, client.w, client.bottom() - l.commands), COMMANDS);
        fb.fill(Rect::new(client.x, l.commands, client.w, 1), COMMANDS_LINE);
        crate::text::segoe(16, false).draw(fb, l.instruction.0, l.instruction.1, &self.instruction(), INSTRUCTION_INK);
        if self.stage == Stage::Key {
            font.draw_label(fb, l.label, KEY_LABEL, i32::MAX, aero_controls::TEXT, self.keys);
            let f = l.field;
            let lit = self.focus == Part::Field || crate::luna_controls::is_hot(f);
            let [top, side, bottom] = if lit { BOX_LIT } else { BOX_REST };
            fb.fill(f, side);
            fb.fill(Rect::new(f.x + 1, f.y, f.w - 2, 1), top);
            fb.fill(Rect::new(f.x + 1, f.bottom() - 1, f.w - 2, 1), bottom);
            fb.fill(f.inset(1, 1, 1, 1), aero_controls::BODY);
            let focused = self.focus == Part::Field;
            let select = (theme.colors.menu_highlight, theme.colors.menu_highlight_text);
            self.key.paint(fb, font, f.inset(3, 0, 3, 0), f.y + (f.h - font.height) / 2, self.hide, focused, theme.colors.text, select);
            let r = l.hide;
            let at = (r.x, r.y + (r.h - 13) / 2);
            aero_controls::lit_by(Some(r), at, || aero_controls::check_box(fb, at.0, at.1, self.hide, self.pressed == Some(Part::Hide), true));
            font.draw_label(fb, (r.x + 16, r.y + (r.h - font.height) / 2), HIDE, i32::MAX, aero_controls::TEXT, self.keys);
            if self.focus == Part::Hide && self.keys {
                let label = Rect::new(r.x + 15, r.y + (r.h - font.height) / 2, font.measure_label(HIDE) + 2, font.height);
                crate::dialog::focus_dots(fb, label, (label.x, label.y), aero_controls::TEXT);
            }
            if self.refused {
                let words = if self.passphrase == Some(false) { KEY_REFUSED_WPA3 } else { KEY_REFUSED };
                font.draw(fb, l.note.0, l.note.1, words, aero_controls::TEXT);
            }
        }
        for (part, r, label) in self.buttons() {
            let default = part == Part::Ok || self.stage != Stage::Key;
            let focused = self.focus == part && self.keys;
            aero_controls::push_button(fb, font, r, label, default, self.pressed == Some(part), focused, self.enabled(part), self.keys);
        }
        let close = aero_controls::close_button(w, self.glass.basic);
        aero_controls::frame(fb, &self.glass, TITLE, (close, self.pressed == Some(Part::Close)));
    }
    fn title_rows(&self) -> std::ops::Range<i32> {
        0..aero_controls::TOP
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        let key = self.stage == Stage::Key;
        match part {
            Part::Field if key => Some(self.l.field),
            Part::Hide if key => Some(self.l.hide),
            Part::Close => Some(aero_controls::close_button(self.l.size.0, self.glass.basic)),
            _ => self.buttons().into_iter().find(|b| b.0 == part).map(|b| b.1),
        }
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        [Part::Field, Part::Hide, Part::Ok, Part::Cancel, Part::Close].into_iter().find(|&p| self.rect(p).is_some_and(|r| r.contains(x, y)))
    }
    fn enabled(&self, part: Part) -> bool {
        part != Part::Ok || !self.key.is_empty()
    }
    fn focus(&self) -> Part {
        self.focus
    }
    fn set_focus(&mut self, part: Part) {
        // Windows' box selects all it holds when it takes the focus.
        if part == Part::Field && self.focus != Part::Field {
            self.key.select_all();
        }
        if part != Part::Close {
            self.focus = part;
        }
    }
    fn tab_stops(&self) -> Vec<Part> {
        match self.stage {
            Stage::Key => [Part::Field, Part::Hide, Part::Ok, Part::Cancel].into_iter().filter(|&p| self.enabled(p)).collect(),
            Stage::Connecting => vec![Part::Cancel],
            Stage::Failed => vec![Part::Close],
        }
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }
    fn show_keys(&mut self) {
        self.keys = true;
    }
    fn enter(&self) -> Part {
        match self.stage {
            Stage::Key if matches!(self.focus, Part::Ok | Part::Cancel) => self.focus,
            Stage::Key => Part::Ok,
            Stage::Connecting => Part::Cancel,
            Stage::Failed => Part::Close,
        }
    }
    fn escape(&self) -> Part {
        Part::Close
    }
    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        if self.focus != Part::Field || self.stage != Stage::Key {
            return None;
        }
        // Never cut, copied nor undone, hidden or shown: the box itself has no such keys.
        self.key.key(key, mods).then(Vec::new)
    }
    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.focus == Part::Field && self.stage == Stage::Key {
            self.key.type_char(ch);
        }
        Vec::new()
    }
    // (No paste: the clipboard's text would be one more copy of the key in the program, which
    // Bevel95 could not wipe; the key is typed.)
    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        match (ch.to_ascii_lowercase(), self.stage) {
            ('s', Stage::Key) => self.set_focus(Part::Field),
            ('h', Stage::Key) => {
                self.hide = !self.hide;
                self.focus = Part::Hide;
            }
            ('l', Stage::Failed) => return vec![Effect::Activate(Part::Close)],
            _ => {}
        }
        Vec::new()
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        match self.focus {
            Part::Field => Vec::new(),
            Part::Hide => {
                self.hide = !self.hide;
                Vec::new()
            }
            p => vec![Effect::Activate(p)],
        }
    }
    fn press(&mut self, part: Option<Part>, _: i32, _: i32) -> Press<Part> {
        match part {
            // shortcut: a click only gives the box the focus (the caret stays); upgrade if the
            // secret box ever places its caret by the pointer.
            Some(Part::Field) => {
                self.set_focus(Part::Field);
                Press::Done
            }
            Some(p) if self.enabled(p) => {
                self.set_focus(p);
                Press::Hold(p)
            }
            _ => Press::Nothing,
        }
    }
    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        if part == Part::Hide {
            self.hide = !self.hide;
            return Vec::new();
        }
        vec![Effect::Activate(part)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page's controls stand at their dialog units of Segoe UI 9 pt: the box 119 x 14 at 70,
    /// 10, "Hide characters" 15 units under it, the two buttons 50 x 14 at the right, 4 apart, and
    /// everything inside the window.
    #[test]
    fn the_dialog_follows_windows_7s_template() {
        let font = crate::text::segoe(12, false);
        let (bx, by) = units(font);
        let l = layout(font, crate::text::segoe(16, false));
        assert_eq!((l.field.w, l.field.h), ((119 * bx + 2) / 4, (14 * by + 4) / 8));
        assert_eq!(l.hide.y - l.field.y, (25 * by + 4) / 8 - (10 * by + 4) / 8);
        assert_eq!((l.ok.w, l.ok.h), ((50 * bx + 2) / 4, (14 * by + 4) / 8));
        assert_eq!(l.cancel.x - l.ok.right(), (4 * bx + 2) / 4);
        let client = aero_controls::client(l.size.0, l.size.1);
        for r in [l.field, l.hide, l.ok, l.cancel] {
            assert!(client.contains(r.x, r.y) && client.contains(r.right() - 1, r.bottom() - 1), "{r:?} in {client:?}");
        }
        assert!(l.field.y > l.instruction.1 && l.commands > l.hide.bottom());
    }

    /// The whole window paints with the one-colour glass the host gives it (1 x 1), on a 1920 x 1080
    /// screen at scale 1, Aero and Basic.
    #[test]
    fn the_dialog_paints_with_a_one_colour_glass() {
        for basic in [false, true] {
            let glass = Glass { glass: Framebuffer::new(1, 1, 0xFF40_6080), at: (0, 0), screen: (1920, 1080), basic, active: true, era: crate::aero_frame::Era::Seven };
            let mut d = KeyDialog::new("Home", glass);
            let fonts = Fonts { regular: crate::text::segoe(12, false), bold: crate::text::segoe_bold(12) };
            d.layout(&fonts);
            let (w, h) = d.size();
            let mut fb = Framebuffer::new(w, h, 0);
            d.paint(&mut fb, &crate::theme::WIN7_DIALOGS, &fonts);
        }
    }

    fn typed_dialog(key: &str) -> KeyDialog {
        let glass = Glass { glass: Framebuffer::new(1, 1, 0xFF00_0000), at: (0, 0), screen: (1, 1), basic: false, active: true, era: crate::aero_frame::Era::Seven };
        let mut d = KeyDialog::new("Home", glass);
        for ch in key.chars() {
            d.typed(ch);
        }
        d
    }

    /// The key is never cut, copied nor undone, hidden or shown: Ctrl+X, Ctrl+C and Ctrl+Z are the
    /// box's and do nothing, and no effect (no clipboard) comes back. OK waits for a key.
    #[test]
    fn the_key_is_never_cut_copied_or_undone() {
        assert!(!typed_dialog("").enabled(Part::Ok));
        for hide in [true, false] {
            let mut d = typed_dialog("s3cret");
            d.hide = hide;
            assert!(d.enabled(Part::Ok));
            let ctrl = Mods { ctrl: true, ..Mods::default() };
            for &k in b"AXCVZ" {
                assert_eq!(d.key(Key::Other(u16::from(k)), ctrl), Some(Vec::new()), "hide {hide}, Ctrl+{}", k as char);
            }
            assert_eq!(d.key.expose(), "s3cret");
        }
    }

    /// A WPA or WPA2 key is 8 to 63 characters (a passphrase) or exactly 64 hexadecimal digits (the
    /// key itself); WPA3 has no hexadecimal key; anything else is refused at OK, in words that fit
    /// the page above the buttons. Made-up keys only.
    #[test]
    fn a_key_the_network_cannot_take_is_refused() {
        let hex64 = "0123456789abcdefABCDEF0123456789abcdef0123456789ABCDEF0123456789";
        assert_eq!(hex64.len(), 64);
        assert_eq!(passphrase_key_type(hex64, true), Some("networkKey"));
        assert_eq!(passphrase_key_type(hex64, false), None);
        assert_eq!(passphrase_key_type(&hex64.replace('0', "g"), true), None, "64 characters, not all hex");
        assert_eq!(passphrase_key_type("abcdefgh", true), Some("passPhrase"));
        assert_eq!(passphrase_key_type(&"x".repeat(63), false), Some("passPhrase"));
        assert_eq!(passphrase_key_type("abcdefg", true), None);
        assert_eq!(passphrase_key_type(&"x".repeat(64), true), None);
        let mut d = typed_dialog("short");
        assert!(d.key_fits(), "not checked without a rule (WEP)");
        d.passphrase = Some(true);
        assert!(!d.key_fits());
        assert!(typed_dialog("long enough").key_fits());
        let font = crate::text::segoe(12, false);
        let l = layout(font, crate::text::segoe(16, false));
        let client = aero_controls::client(l.size.0, l.size.1);
        for words in [KEY_REFUSED, KEY_REFUSED_WPA3] {
            assert!(l.note.0 + font.measure(words) <= client.right() - 4, "{words}");
        }
        assert!(l.note.1 > l.hide.bottom() && l.note.1 + font.height <= l.commands);
        // Painted with it.
        d.refused = true;
        let fonts = Fonts { regular: font, bold: crate::text::segoe_bold(12) };
        d.layout(&fonts);
        let mut fb = Framebuffer::new(d.size().0, d.size().1, 0);
        d.paint(&mut fb, &crate::theme::WIN7_DIALOGS, &fonts);
    }

    /// OK's host moves the key out: the box is left empty (and OK grey).
    #[test]
    fn taking_the_key_leaves_the_box_empty() {
        let mut d = typed_dialog("s3cret");
        let key = d.key.take();
        assert_eq!((key.expose(), d.key.is_empty(), d.enabled(Part::Ok)), ("s3cret", true, false));
    }
}
