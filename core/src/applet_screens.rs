//! The faithful applet screens of lot 4 (2026-12-16): Mouse, Keyboard, Sounds and
//! Accessibility, each in its era's dress (the classic property sheet, XP's, Vista/7's), with
//! the settings those applets really had where they can be applied without touching a system
//! file: per-user values under `HKCU\Control Panel\...`, written by the host only after the
//! person confirms (`write_plan` is pure and testable; this module writes nothing).
//!
//! What a screen cannot apply honestly stays a link to today's real settings page (the
//! `Real` each screen names: pointer schemes and hardware, sound devices and event sounds,
//! Magnifier/Narrator and the rest of Ease of Access). No password ever passes through here,
//! and nothing under HKLM is ever in a write plan.

use crate::control_panel::{Look, Real};
use crate::dialog::{self, TitleButtons};
use crate::fb::{Framebuffer, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::text::Fonts;
use crate::theme::{Era, Theme, rgb};
use crate::window::{self, TitleButton};

/// Which applet screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Mouse,
    Keyboard,
    Sounds,
    Accessibility,
}

impl Screen {
    /// The catalog id this screen answers to.
    pub const fn id(self) -> &'static str {
        match self {
            Screen::Mouse => "mouse",
            Screen::Keyboard => "keyboard",
            Screen::Sounds => "sounds",
            Screen::Accessibility => "accessibility",
        }
    }

    /// The screen of a catalog id, if this lot painted it.
    pub fn of_id(id: &str) -> Option<Screen> {
        [Screen::Mouse, Screen::Keyboard, Screen::Sounds, Screen::Accessibility].into_iter().find(|s| s.id() == id)
    }

    /// Its title in `look`, as that Windows titled it.
    pub const fn title(self, look: Look) -> &'static str {
        match (self, look) {
            (Screen::Mouse, Look::Vista | Look::Seven) => "Mouse",
            (Screen::Mouse, _) => "Mouse Properties",
            (Screen::Keyboard, Look::Vista | Look::Seven) => "Keyboard",
            (Screen::Keyboard, _) => "Keyboard Properties",
            (Screen::Sounds, Look::Xp) => "Sounds and Audio Devices Properties",
            (Screen::Sounds, Look::Vista | Look::Seven) => "Sound",
            (Screen::Sounds, Look::Win31) => "Sound",
            (Screen::Sounds, _) => "Sounds Properties",
            (Screen::Accessibility, Look::Vista | Look::Seven) => "Ease of Access Center",
            (Screen::Accessibility, _) => "Accessibility Options",
        }
    }

    /// Today's real equivalent, for what this screen does not apply itself.
    pub const fn real(self) -> Real {
        match self {
            Screen::Mouse => Real::ControlName("Microsoft.Mouse"),
            Screen::Keyboard => Real::ControlName("Microsoft.Keyboard"),
            Screen::Sounds => Real::ControlName("Microsoft.Sound"),
            Screen::Accessibility => Real::ControlName("Microsoft.EaseOfAccessCenter"),
        }
    }

    /// The tabs across the top, as the applet had them (only the tabs this screen paints
    /// fields for; the rest of the applet is the real page's, through the link button).
    pub const fn tabs(self) -> &'static [&'static str] {
        match self {
            Screen::Mouse => &["Buttons", "Pointer Options", "Wheel"],
            Screen::Keyboard => &["Speed"],
            Screen::Sounds => &["Sounds"],
            Screen::Accessibility => &["Keyboard", "Sound", "Display", "Mouse"],
        }
    }
}

/// A value a write plan sets under HKCU.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegValue {
    /// A string value (most of Control Panel's are, numbers included).
    Sz(String),
    Dword(u32),
}

/// One registry write of a plan: `HKCU\<key>`, value `name`. Never HKLM, by construction:
/// every key below is a `Control Panel` subkey of the current user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegWrite {
    pub key: &'static str,
    pub name: &'static str,
    pub value: RegValue,
}

/// How a field is shown and edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Check,
    Slider { min: i32, max: i32, step: i32 },
    Choice(&'static [&'static str]),
}

/// One setting on a screen.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub id: &'static str,
    pub label: &'static str,
    /// Which tab it stands on.
    pub tab: usize,
    pub kind: FieldKind,
    /// The value when the host could not read the person's (Windows' own default).
    pub default: i32,
}

const MOUSE_FIELDS: &[Field] = &[
    Field { id: "swap_buttons", label: "Switch primary and secondary buttons", tab: 0, kind: FieldKind::Check, default: 0 },
    Field { id: "double_click_speed", label: "Double-click speed", tab: 0, kind: FieldKind::Slider { min: 200, max: 900, step: 50 }, default: 500 },
    Field { id: "pointer_speed", label: "Select a pointer speed", tab: 1, kind: FieldKind::Slider { min: 1, max: 20, step: 1 }, default: 10 },
    Field { id: "enhance_pointer", label: "Enhance pointer precision", tab: 1, kind: FieldKind::Check, default: 1 },
    Field { id: "snap_to", label: "Snap To: automatically move pointer to the default button", tab: 1, kind: FieldKind::Check, default: 0 },
    Field { id: "pointer_trails", label: "Display pointer trails", tab: 1, kind: FieldKind::Slider { min: 0, max: 7, step: 1 }, default: 0 },
    Field { id: "wheel_lines", label: "Roll the wheel one notch to scroll (lines)", tab: 2, kind: FieldKind::Slider { min: 1, max: 10, step: 1 }, default: 3 },
];

const KEYBOARD_FIELDS: &[Field] = &[
    Field { id: "repeat_delay", label: "Repeat delay", tab: 0, kind: FieldKind::Slider { min: 0, max: 3, step: 1 }, default: 1 },
    Field { id: "repeat_rate", label: "Repeat rate", tab: 0, kind: FieldKind::Slider { min: 0, max: 31, step: 1 }, default: 31 },
    Field { id: "cursor_blink", label: "Cursor blink rate (ms)", tab: 0, kind: FieldKind::Slider { min: 200, max: 1200, step: 100 }, default: 530 },
];

const SOUNDS_FIELDS: &[Field] = &[Field {
    id: "scheme",
    label: "Sound Scheme",
    tab: 0,
    kind: FieldKind::Choice(&["Windows Default", "No Sounds"]),
    default: 0,
}];

const ACCESSIBILITY_FIELDS: &[Field] = &[
    Field { id: "sticky_keys", label: "Use StickyKeys", tab: 0, kind: FieldKind::Check, default: 0 },
    Field { id: "filter_keys", label: "Use FilterKeys", tab: 0, kind: FieldKind::Check, default: 0 },
    Field { id: "toggle_keys", label: "Use ToggleKeys", tab: 0, kind: FieldKind::Check, default: 0 },
    Field { id: "sound_sentry", label: "Use SoundSentry (visual warnings for sounds)", tab: 1, kind: FieldKind::Check, default: 0 },
    Field { id: "high_contrast", label: "Use High Contrast", tab: 2, kind: FieldKind::Check, default: 0 },
    Field { id: "mouse_keys", label: "Use MouseKeys (pointer from the numeric keypad)", tab: 3, kind: FieldKind::Check, default: 0 },
];

/// The fields of a screen.
pub fn fields(screen: Screen) -> &'static [Field] {
    match screen {
        Screen::Mouse => MOUSE_FIELDS,
        Screen::Keyboard => KEYBOARD_FIELDS,
        Screen::Sounds => SOUNDS_FIELDS,
        Screen::Accessibility => ACCESSIBILITY_FIELDS,
    }
}

/// The accessibility flags' registry places: field id, subkey, and the "on" bit. The other
/// bits of the person's flags are preserved: the host hands in the flags it read, and the
/// plan sets or clears only the on bit.
const ACCESS_FLAGS: &[(&str, &str)] = &[
    ("sticky_keys", "Control Panel\\Accessibility\\StickyKeys"),
    ("filter_keys", "Control Panel\\Accessibility\\FilterKeys"),
    ("toggle_keys", "Control Panel\\Accessibility\\ToggleKeys"),
    ("sound_sentry", "Control Panel\\Accessibility\\SoundSentry"),
    ("high_contrast", "Control Panel\\Accessibility\\HighContrast"),
    ("mouse_keys", "Control Panel\\Accessibility\\MouseKeys"),
];

/// The settings as a screen holds them: a value per field, what was read at the start (the
/// plan writes only what changed), and the accessibility flags as read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub screen: Screen,
    values: Vec<i32>,
    initial: Vec<i32>,
    /// The Flags values as read, by field id (Accessibility only).
    flags: Vec<(&'static str, i64)>,
}

impl Settings {
    /// The defaults (what the host could not read).
    pub fn defaults(screen: Screen) -> Settings {
        let values: Vec<i32> = fields(screen).iter().map(|f| f.default).collect();
        Settings { screen, initial: values.clone(), values, flags: Vec::new() }
    }

    /// The person's settings as the host read them: `read` gives a field's value by id
    /// (`None`: the default stands). Values are clamped to their field.
    pub fn from_read(screen: Screen, read: impl Fn(&str) -> Option<i32>) -> Settings {
        let mut settings = Settings::defaults(screen);
        for (i, field) in fields(screen).iter().enumerate() {
            if let Some(value) = read(field.id) {
                settings.values[i] = clamp(field, value);
            }
        }
        settings.initial = settings.values.clone();
        settings
    }

    /// The accessibility Flags as read (so a plan preserves their other bits).
    pub fn with_flags(mut self, flags: Vec<(&'static str, i64)>) -> Settings {
        self.flags = flags;
        self
    }

    pub fn value(&self, id: &str) -> Option<i32> {
        fields(self.screen).iter().position(|f| f.id == id).map(|i| self.values[i])
    }

    pub fn set(&mut self, id: &str, value: i32) {
        if let Some(i) = fields(self.screen).iter().position(|f| f.id == id) {
            self.values[i] = clamp(&fields(self.screen)[i], value);
        }
    }

    pub fn dirty(&self) -> bool {
        self.values != self.initial
    }

    /// Applied: what stands now is the new starting point (Apply grays again).
    pub fn applied(&mut self) {
        self.initial = self.values.clone();
    }

    /// The HKCU writes that apply what changed, and only what changed. Empty when nothing
    /// did. The host confirms with the person before writing any of it.
    pub fn write_plan(&self) -> Vec<RegWrite> {
        let mut plan = Vec::new();
        let mut push = |key: &'static str, name: &'static str, value: String| {
            plan.push(RegWrite { key, name, value: RegValue::Sz(value) });
        };
        for (i, field) in fields(self.screen).iter().enumerate() {
            if self.values[i] == self.initial[i] {
                continue;
            }
            let value = self.values[i];
            match (self.screen, field.id) {
                (Screen::Mouse, "swap_buttons") => push("Control Panel\\Mouse", "SwapMouseButtons", value.to_string()),
                (Screen::Mouse, "double_click_speed") => push("Control Panel\\Mouse", "DoubleClickSpeed", value.to_string()),
                (Screen::Mouse, "pointer_speed") => push("Control Panel\\Mouse", "MouseSensitivity", value.to_string()),
                (Screen::Mouse, "enhance_pointer") => {
                    // Enhance pointer precision is MouseSpeed with its two thresholds.
                    push("Control Panel\\Mouse", "MouseSpeed", value.to_string());
                    push("Control Panel\\Mouse", "MouseThreshold1", if value == 1 { "6".into() } else { "0".into() });
                    push("Control Panel\\Mouse", "MouseThreshold2", if value == 1 { "10".into() } else { "0".into() });
                }
                (Screen::Mouse, "snap_to") => push("Control Panel\\Mouse", "SnapToDefaultButton", value.to_string()),
                (Screen::Mouse, "pointer_trails") => push("Control Panel\\Mouse", "MouseTrails", value.to_string()),
                (Screen::Mouse, "wheel_lines") => push("Control Panel\\Desktop", "WheelScrollLines", value.to_string()),
                (Screen::Keyboard, "repeat_delay") => push("Control Panel\\Keyboard", "KeyboardDelay", value.to_string()),
                (Screen::Keyboard, "repeat_rate") => push("Control Panel\\Keyboard", "KeyboardSpeed", value.to_string()),
                (Screen::Keyboard, "cursor_blink") => push("Control Panel\\Desktop", "CursorBlinkRate", value.to_string()),
                (Screen::Sounds, "scheme") => {
                    // The scheme's name is the default value of AppEvents\Schemes.
                    push("AppEvents\\Schemes", "", if value == 1 { ".None".into() } else { ".Default".into() });
                }
                (Screen::Accessibility, id) => {
                    if let Some((_, key)) = ACCESS_FLAGS.iter().find(|(f, _)| *f == id) {
                        let read = self.flags.iter().find(|(f, _)| *f == id).map_or(0, |(_, flags)| *flags);
                        let flags = if value == 1 { read | 1 } else { read & !1 };
                        push(key, "Flags", flags.to_string());
                    }
                }
                _ => {}
            }
        }
        plan
    }

    /// A line saying what Apply would change, for the host's confirmation.
    pub fn change_words(&self) -> Vec<String> {
        fields(self.screen)
            .iter()
            .enumerate()
            .filter(|(i, _)| self.values[*i] != self.initial[*i])
            .map(|(i, field)| format!("{}: {}", field.label, describe(field, self.values[i])))
            .collect()
    }
}

fn clamp(field: &Field, value: i32) -> i32 {
    match field.kind {
        FieldKind::Check => i32::from(value != 0),
        FieldKind::Slider { min, max, .. } => value.clamp(min, max),
        FieldKind::Choice(choices) => value.clamp(0, choices.len() as i32 - 1),
    }
}

fn describe(field: &Field, value: i32) -> String {
    match field.kind {
        FieldKind::Check => if value == 1 { "on".into() } else { "off".into() },
        FieldKind::Slider { .. } => value.to_string(),
        FieldKind::Choice(choices) => choices.get(value as usize).copied().unwrap_or("").to_string(),
    }
}

// ---- The window -------------------------------------------------------------

const WIDTH: i32 = 420;
const MARGIN: i32 = 11;
const TABS_Y: i32 = 28;
const TAB_H: i32 = 20;
const BODY: Rect = Rect::new(MARGIN, TABS_Y + TAB_H, WIDTH - 2 * MARGIN, 196);
const FIELD_H: i32 = 30;
const BUTTON_W: i32 = 75;
const BUTTON_H: i32 = 23;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    TitleClose,
    Tab(usize),
    /// A field's control (its place in `fields(screen)`).
    Field(usize),
    /// A slider's track, for dragging.
    Slider(usize),
    Ok,
    Cancel,
    Apply,
    /// The link to today's real settings page (what this screen does not apply itself).
    RealSettings,
}

/// The applet window.
#[derive(Clone, Debug)]
pub struct AppletWindow {
    pub look: Look,
    pub settings: Settings,
    tab: usize,
    focus: Part,
    pressed: Option<Part>,
    active: bool,
    keys: bool,
}

impl AppletWindow {
    pub fn new(look: Look, settings: Settings) -> AppletWindow {
        AppletWindow { look, settings, tab: 0, focus: Part::Ok, pressed: None, active: true, keys: look.era().always_shows_keys() }
    }

    pub fn screen(&self) -> Screen {
        self.settings.screen
    }

    pub fn era(&self) -> Era {
        self.look.era()
    }

    fn tab_fields(&self) -> Vec<usize> {
        fields(self.screen()).iter().enumerate().filter(|(_, f)| f.tab == self.tab).map(|(i, _)| i).collect()
    }

    fn field_rect(&self, i: usize) -> Option<Rect> {
        let place = self.tab_fields().iter().position(|&f| f == i)?;
        Some(Rect::new(BODY.x + 12, BODY.y + 12 + place as i32 * FIELD_H, BODY.w - 24, FIELD_H - 4))
    }

    fn slider_track(&self, i: usize) -> Option<Rect> {
        let r = self.field_rect(i)?;
        Some(Rect::new(r.x + 170, r.y + 8, r.w - 210, 6))
    }

    fn buttons_y(&self) -> i32 {
        BODY.bottom() + 10
    }

    fn set_from_track(&mut self, i: usize, x: i32) {
        let (Some(track), Some(field)) = (self.slider_track(i), fields(self.screen()).get(i)) else { return };
        let FieldKind::Slider { min, max, step } = field.kind else { return };
        let span = (max - min).max(1);
        let at = ((x - track.x).clamp(0, track.w) * span + track.w / 2) / track.w.max(1);
        let stepped = min + (at / step) * step;
        self.settings.values[i] = stepped.clamp(min, max);
    }

    fn nudge(&mut self, i: usize, delta: i32) {
        let Some(field) = fields(self.screen()).get(i) else { return };
        match field.kind {
            FieldKind::Check => self.settings.values[i] = 1 - self.settings.values[i],
            FieldKind::Slider { step, .. } => {
                let value = self.settings.values[i] + delta * step;
                self.settings.values[i] = clamp(field, value);
            }
            FieldKind::Choice(choices) => {
                let n = choices.len() as i32;
                self.settings.values[i] = (self.settings.values[i] + delta).rem_euclid(n);
            }
        }
    }
}

impl Form for AppletWindow {
    type Part = Part;

    fn title(&self) -> &str {
        self.screen().title(self.look)
    }
    fn size(&self) -> (i32, i32) {
        (WIDTH, self.buttons_y() + BUTTON_H + 10)
    }
    fn layout(&mut self, _fonts: &Fonts) {}

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let c = &theme.colors;
        let font = fonts.regular;
        let held = |p: Part| self.pressed == Some(p);
        let buttons = TitleButtons { help: None, close: self.rect(Part::TitleClose).map(|r| (r, held(Part::TitleClose))) };
        dialog::window_frame(fb, theme, fonts, self.era(), self.title(), &buttons);
        // The tabs: the front one joined to the body, as a property sheet's.
        let mut x = MARGIN + 4;
        for (i, label) in self.screen().tabs().iter().enumerate() {
            let w = font.measure(label) + 16;
            let r = Rect::new(x, TABS_Y + if i == self.tab { 0 } else { 2 }, w, TAB_H - if i == self.tab { 0 } else { 2 });
            fb.fill(r, c.face);
            fb.frame(r, c.highlight, c.shadow);
            if i == self.tab {
                fb.hline(r.x + 1, r.bottom() - 1, r.w - 2, c.face);
            }
            font.draw(fb, r.x + 8, r.y + 4, label, c.text);
            x += w + 2;
        }
        fb.fill(BODY, c.face);
        fb.frame(BODY, c.highlight, c.shadow);
        fb.frame(BODY.inset(1, 1, 1, 1), c.light, c.dark_shadow);
        for i in self.tab_fields() {
            let field = &fields(self.screen())[i];
            let Some(r) = self.field_rect(i) else { continue };
            let value = self.settings.values[i];
            match field.kind {
                FieldKind::Check => {
                    let box_r = Rect::new(r.x, r.y + 2, 13, 13);
                    fb.fill(box_r, rgb(0xFFFFFF));
                    fb.frame(box_r, c.shadow, c.highlight);
                    if value == 1 {
                        for d in 0..7 {
                            fb.set(box_r.x + 3 + d, box_r.y + 6 + (d / 2), c.text);
                            fb.set(box_r.x + 9 - d, box_r.y + 9 - (d / 2), c.text);
                        }
                    }
                    font.draw(fb, r.x + 18, r.y + 2, field.label, c.text);
                }
                FieldKind::Slider { min, max, .. } => {
                    font.draw(fb, r.x, r.y + 2, field.label, c.text);
                    if let Some(track) = self.slider_track(i) {
                        fb.fill(track, c.shadow);
                        fb.frame(track, c.dark_shadow, c.highlight);
                        let span = (max - min).max(1);
                        let at = track.x + (value - min) * track.w / span;
                        let thumb = Rect::new(at - 5, track.y - 5, 11, 16);
                        fb.fill(thumb, c.face);
                        fb.frame(thumb, c.highlight, c.dark_shadow);
                        font.draw(fb, track.right() + 8, r.y + 2, &value.to_string(), c.text);
                    }
                }
                FieldKind::Choice(choices) => {
                    font.draw(fb, r.x, r.y + 2, field.label, c.text);
                    let well = Rect::new(r.x + 120, r.y, 190, 21);
                    let inside = dialog::well(fb, well, c);
                    font.draw(fb, inside.x + 3, inside.y + 2, choices.get(value as usize).copied().unwrap_or(""), c.text);
                    font.draw(fb, well.right() + 8, r.y + 2, "< >", c.text);
                }
            }
            if self.focus == Part::Field(i) && self.keys && self.active {
                fb.frame(r.inset(0, 0, 0, 2), c.shadow, c.shadow);
            }
        }
        // The link to the real page, and OK / Cancel / Apply.
        let y = self.buttons_y();
        let real = Rect::new(MARGIN, y, 190, BUTTON_H);
        dialog::push_button(fb, theme, font, real, "Windows settings...", false, held(Part::RealSettings), self.focus == Part::RealSettings && self.keys, true, self.keys);
        for (k, (part, label)) in [(Part::Ok, "OK"), (Part::Cancel, "Cancel"), (Part::Apply, "&Apply")].into_iter().enumerate() {
            let r = Rect::new(WIDTH - MARGIN - (3 - k as i32) * BUTTON_W - (2 - k as i32) * 6, y, BUTTON_W, BUTTON_H);
            dialog::push_button(fb, theme, font, r, label, part == Part::Ok, held(part), self.focus == part && self.keys && self.active, self.enabled(part), self.keys);
        }
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        let y = self.buttons_y();
        Some(match part {
            Part::TitleClose => window::title_button_rect(WIDTH, TitleButton::Close),
            Part::Tab(i) => {
                // Measured without the font: the paint places them the same way from the labels'
                // lengths at the classic scale (PROVISIONAL: hit areas follow the paint closely
                // enough for a click; the keyboard reaches every tab too).
                let mut x = MARGIN + 4;
                for (k, label) in self.screen().tabs().iter().enumerate() {
                    let w = label.len() as i32 * 6 + 16;
                    if k == i {
                        return Some(Rect::new(x, TABS_Y, w, TAB_H));
                    }
                    x += w + 2;
                }
                return None;
            }
            Part::Field(i) => return self.field_rect(i),
            Part::Slider(i) => return self.slider_track(i).map(|t| Rect::new(t.x - 6, t.y - 6, t.w + 12, 18)),
            Part::RealSettings => Rect::new(MARGIN, y, 190, BUTTON_H),
            Part::Ok => Rect::new(WIDTH - MARGIN - 3 * BUTTON_W - 12, y, BUTTON_W, BUTTON_H),
            Part::Cancel => Rect::new(WIDTH - MARGIN - 2 * BUTTON_W - 6, y, BUTTON_W, BUTTON_H),
            Part::Apply => Rect::new(WIDTH - MARGIN - BUTTON_W, y, BUTTON_W, BUTTON_H),
        })
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        [Part::TitleClose, Part::Ok, Part::Cancel, Part::Apply, Part::RealSettings]
            .into_iter()
            .chain((0..self.screen().tabs().len()).map(Part::Tab))
            .chain(self.tab_fields().into_iter().map(Part::Slider))
            .chain(self.tab_fields().into_iter().map(Part::Field))
            .find(|&p| self.rect(p).is_some_and(|r| r.contains(x, y)))
    }

    fn enabled(&self, part: Part) -> bool {
        match part {
            Part::Apply => self.settings.dirty(),
            _ => true,
        }
    }
    fn focus(&self) -> Part {
        self.focus
    }
    fn set_focus(&mut self, part: Part) {
        match part {
            Part::TitleClose | Part::Slider(_) => {}
            Part::Tab(i) => self.tab = i.min(self.screen().tabs().len() - 1),
            p => self.focus = p,
        }
    }
    fn tab_stops(&self) -> Vec<Part> {
        let mut stops: Vec<Part> = self.tab_fields().into_iter().map(Part::Field).collect();
        stops.extend([Part::RealSettings, Part::Ok, Part::Cancel]);
        if self.enabled(Part::Apply) {
            stops.push(Part::Apply);
        }
        stops
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }
    fn set_active(&mut self, active: bool) {
        self.active = active;
    }
    fn show_keys(&mut self) {
        self.keys = true;
    }
    fn enter(&self) -> Part {
        Part::Ok
    }
    fn escape(&self) -> Part {
        Part::Cancel
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        if mods.ctrl && key == Key::Tab {
            self.tab = (self.tab + 1) % self.screen().tabs().len();
            return Some(Vec::new());
        }
        let Part::Field(i) = self.focus else { return None };
        match key {
            Key::Left | Key::Down => self.nudge(i, -1),
            Key::Right | Key::Up => self.nudge(i, 1),
            Key::Home => {
                if let FieldKind::Slider { min, .. } = fields(self.screen())[i].kind {
                    self.settings.values[i] = min;
                }
            }
            Key::End => {
                if let FieldKind::Slider { max, .. } = fields(self.screen())[i].kind {
                    self.settings.values[i] = max;
                }
            }
            _ => return None,
        }
        Some(Vec::new())
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        match ch.to_ascii_lowercase() {
            'a' if self.enabled(Part::Apply) => vec![Effect::Activate(Part::Apply)],
            _ => Vec::new(),
        }
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        match self.focus {
            Part::Field(i) => {
                if matches!(fields(self.screen())[i].kind, FieldKind::Check) {
                    self.nudge(i, 1);
                }
                Vec::new()
            }
            p if self.enabled(p) => vec![Effect::Activate(p)],
            _ => Vec::new(),
        }
    }

    fn press(&mut self, part: Option<Part>, x: i32, _y: i32) -> Press<Part> {
        match part {
            Some(Part::Tab(i)) => {
                self.tab = i;
                Press::Done
            }
            Some(Part::Slider(i)) if matches!(fields(self.screen())[i].kind, FieldKind::Slider { .. }) => {
                self.focus = Part::Field(i);
                self.set_from_track(i, x);
                Press::Grab(Part::Slider(i), 0)
            }
            Some(Part::Field(i)) => {
                self.focus = Part::Field(i);
                match fields(self.screen())[i].kind {
                    FieldKind::Check => self.nudge(i, 1),
                    FieldKind::Choice(_) => self.nudge(i, 1),
                    FieldKind::Slider { .. } => {}
                }
                Press::Done
            }
            Some(p) if !self.enabled(p) => Press::Done,
            Some(p) => {
                if p != Part::TitleClose {
                    self.focus = p;
                }
                Press::Hold(p)
            }
            None => Press::Nothing,
        }
    }

    fn drag(&mut self, part: Part, _grab_y: i32, _value: i32, x: i32, _y: i32) -> bool {
        if let Part::Slider(i) = part {
            let before = self.settings.values[i];
            self.set_from_track(i, x);
            return self.settings.values[i] != before;
        }
        false
    }

    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        vec![Effect::Activate(part)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plan_writes_only_what_changed_and_only_under_hkcu() {
        let mut settings = Settings::from_read(Screen::Mouse, |id| match id {
            "pointer_speed" => Some(10),
            "swap_buttons" => Some(0),
            _ => None,
        });
        assert!(!settings.dirty());
        assert!(settings.write_plan().is_empty());
        settings.set("pointer_speed", 14);
        settings.set("swap_buttons", 1);
        settings.set("enhance_pointer", 0);
        let plan = settings.write_plan();
        assert_eq!(plan.len(), 5, "speed, swap, and precision's three values: {plan:?}");
        assert!(plan.iter().all(|w| w.key.starts_with("Control Panel\\")));
        assert!(plan.contains(&RegWrite { key: "Control Panel\\Mouse", name: "MouseSensitivity", value: RegValue::Sz("14".into()) }));
        assert!(plan.contains(&RegWrite { key: "Control Panel\\Mouse", name: "MouseThreshold1", value: RegValue::Sz("0".into()) }));
        settings.applied();
        assert!(settings.write_plan().is_empty(), "applied: nothing left to write");
        // Values clamp to their fields.
        settings.set("pointer_speed", 99);
        assert_eq!(settings.value("pointer_speed"), Some(20));
    }

    #[test]
    fn accessibility_flags_keep_their_other_bits() {
        let mut settings = Settings::defaults(Screen::Accessibility).with_flags(vec![("sticky_keys", 510), ("toggle_keys", 63)]);
        settings.set("sticky_keys", 1);
        let plan = settings.write_plan();
        assert_eq!(
            plan,
            vec![RegWrite { key: "Control Panel\\Accessibility\\StickyKeys", name: "Flags", value: RegValue::Sz("511".into()) }]
        );
        // ToggleKeys read as on (63) but the field defaulted off: no change, no write, until
        // the host reads it into the field as it should.
        let read = Settings::from_read(Screen::Accessibility, |id| (id == "toggle_keys").then_some(1))
            .with_flags(vec![("toggle_keys", 63)]);
        assert!(read.write_plan().is_empty());
    }

    #[test]
    fn keyboard_and_sounds_plans() {
        let mut keyboard = Settings::defaults(Screen::Keyboard);
        keyboard.set("repeat_rate", 20);
        keyboard.set("cursor_blink", 700);
        let plan = keyboard.write_plan();
        assert!(plan.contains(&RegWrite { key: "Control Panel\\Keyboard", name: "KeyboardSpeed", value: RegValue::Sz("20".into()) }));
        assert!(plan.contains(&RegWrite { key: "Control Panel\\Desktop", name: "CursorBlinkRate", value: RegValue::Sz("700".into()) }));
        let mut sounds = Settings::defaults(Screen::Sounds);
        sounds.set("scheme", 1);
        assert_eq!(
            sounds.write_plan(),
            vec![RegWrite { key: "AppEvents\\Schemes", name: "", value: RegValue::Sz(".None".into()) }]
        );
        assert_eq!(Screen::Sounds.title(Look::Xp), "Sounds and Audio Devices Properties");
        assert_eq!(Screen::Accessibility.title(Look::Seven), "Ease of Access Center");
    }

    #[test]
    fn the_window_edits_by_click_and_key() {
        let mut w = AppletWindow::new(Look::Xp, Settings::defaults(Screen::Mouse));
        let swap = w.rect(Part::Field(0)).unwrap();
        assert_eq!(w.press(Some(Part::Field(0)), swap.x + 4, swap.y + 4), Press::Done);
        assert_eq!(w.settings.value("swap_buttons"), Some(1));
        assert!(w.enabled(Part::Apply));
        w.key(Key::Tab, Mods { shift: false, ctrl: true });
        assert_eq!(w.tab, 1, "Ctrl+Tab walks the tabs");
        let speed = w.rect(Part::Slider(2)).unwrap();
        w.press(Some(Part::Slider(2)), speed.right() - 2, speed.y + 4);
        assert_eq!(w.settings.value("pointer_speed"), Some(20));
        w.focus = Part::Field(2);
        w.key(Key::Left, Mods::default());
        assert_eq!(w.settings.value("pointer_speed"), Some(19));
    }
}
