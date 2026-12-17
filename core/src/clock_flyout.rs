//! The clock flyout Vista and 7 opened on a click on the tray clock
//! (lot 10, 2026-12-17): the analog clock, the digital time and date,
//! and the month calendar with today ringed, over the Aero glass the
//! host composes. The classic eras and XP opened Date/Time Properties
//! on a double-click instead (`crate::datetime`, already theirs); this
//! is only Vista/7's single-click flyout, with "Change date and time
//! settings..." leading to the real page, as theirs did.
//!
//! Drawn by code from the measured furniture; no Microsoft picture is
//! copied. The host owns the real time and the window.

use crate::datetime::{Moment, days_in_month, weekday};
use crate::fb::{Framebuffer, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::text::Fonts;
use crate::theme::{Era, Theme, rgb};
use crate::window::{self, ButtonLook, Frame, TitleButton};

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
    "December",
];
const WEEKDAYS: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];

/// The flyout's state: the moment it shows and the month on show (the
/// arrows move the month away from today, as Vista/7 allowed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Icon,
    Minimize,
    Maximize,
    Close,
    PrevMonth,
    NextMonth,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockFlyout {
    pub now: Moment,
    pub shown_year: i32,
    pub shown_month: u32,
    pub era: Era,
    focus: Part,
    pressed: Option<Part>,
    active: bool,
}

impl ClockFlyout {
    pub fn new(now: Moment) -> ClockFlyout {
        ClockFlyout::for_era(now, false)
    }
    pub fn for_era(now: Moment, _vista: bool) -> ClockFlyout {
        ClockFlyout { now, shown_year: now.year, shown_month: now.month, era: Era::Win2000, focus: Part::Settings, pressed: None, active: true }
    }

    pub fn size(&self) -> (i32, i32) {
        (320, 300)
    }

    /// The previous/next month arrows' rectangles.
    pub fn prev_rect(&self) -> Rect {
        Rect::new(150, 108, 20, 18)
    }
    pub fn next_rect(&self) -> Rect {
        Rect::new(286, 108, 20, 18)
    }
    /// "Change date and time settings..." at the foot.
    pub fn settings_rect(&self) -> Rect {
        Rect::new(16, 268, 240, 18)
    }

    pub fn step_month(&mut self, by: i32) {
        let total = self.shown_year * 12 + (self.shown_month as i32 - 1) + by;
        self.shown_year = total.div_euclid(12);
        self.shown_month = (total.rem_euclid(12) + 1) as u32;
    }

    /// The digital time as the flyout wrote it ("4:59:32 PM").
    pub fn digital_text(&self) -> String {
        crate::datetime::time_text(self.now)
    }

    /// The date line ("Thursday, December 17, 2026" in full names).
    pub fn date_text(&self) -> String {
        const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
        format!(
            "{}, {} {}, {}",
            DAYS[weekday(self.now.year, self.now.month, self.now.day) as usize],
            MONTHS[(self.now.month - 1) as usize],
            self.now.day,
            self.now.year
        )
    }

    /// Paints the flyout's content into `fb` at (0, 0), its `size`.
    pub fn paint_content(&self, fb: &mut Framebuffer, fonts: &Fonts) {
        let (w, h) = self.size();
        // Aero glass ground, simulated: pale blue gradient, white edge.
        for row in 0..h {
            let t = row * 40 / h.max(1);
            fb.hline(0, row, w, rgb((((0xE8 - t / 2) << 16) | ((0xF2 - t / 2) << 8) | (0xFB - t / 4)) as u32));
        }
        fb.frame(Rect::new(0, 0, w, h), rgb(0xFFFFFF), rgb(0x8FB0D8));
        self.paint_analog(fb);
        fonts.bold.draw(fb, 140, 24, &self.digital_text(), rgb(0x1F3864));
        fonts.regular.draw(fb, 140, 46, &self.date_text(), rgb(0x404040));
        // Month calendar.
        let title = format!("{} {}", MONTHS[(self.shown_month - 1) as usize], self.shown_year);
        fonts.bold.draw(fb, 176, 110, &title, rgb(0x1F3864));
        fonts.regular.draw(fb, self.prev_rect().x + 6, self.prev_rect().y + 2, "<", rgb(0x0066CC));
        fonts.regular.draw(fb, self.next_rect().x + 6, self.next_rect().y + 2, ">", rgb(0x0066CC));
        let (gx, gy, cw, ch) = (150, 134, 22, 18);
        for (i, day) in WEEKDAYS.iter().enumerate() {
            fonts.regular.draw(fb, gx + i as i32 * cw + 3, gy, day, rgb(0x595959));
        }
        let first = weekday(self.shown_year, self.shown_month, 1) as i32;
        let days = days_in_month(self.shown_year, self.shown_month) as i32;
        for day in 1..=days {
            let cell = first + day - 1;
            let (x, y) = (gx + (cell % 7) * cw, gy + 18 + (cell / 7) * ch);
            let today = (self.shown_year, self.shown_month, day as u32) == (self.now.year, self.now.month, self.now.day);
            if today {
                fb.fill(Rect::new(x, y - 2, cw - 2, ch), rgb(0xDCEBFC));
                fb.frame(Rect::new(x, y - 2, cw - 2, ch), rgb(0x3399FF), rgb(0x3399FF));
            }
            let text = day.to_string();
            let tw = fonts.regular.measure(&text);
            fonts.regular.draw(fb, x + (cw - tw) / 2, y, &text, rgb(0x1F3864));
        }
        let settings = self.settings_rect();
        fonts.regular.draw(fb, settings.x, settings.y, "Change date and time settings...", rgb(0x0066CC));
    }

    fn paint_analog(&self, fb: &mut Framebuffer) {
        let (cx, cy, r) = (70, 76, 52);
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                let d2 = (x - cx) * (x - cx) + (y - cy) * (y - cy);
                if d2 <= r * r {
                    fb.set(x, y, if d2 > (r - 3) * (r - 3) { rgb(0x8FB0D8) } else { rgb(0xFFFFFF) });
                }
            }
        }
        // Hour ticks.
        for hour in 0..12 {
            let (sin, cos) = angle(hour as f64 * 30.0);
            let (x0, y0) = (cx + (sin * (r - 10) as f64) as i32, cy - (cos * (r - 10) as f64) as i32);
            let (x1, y1) = (cx + (sin * (r - 5) as f64) as i32, cy - (cos * (r - 5) as f64) as i32);
            line(fb, x0, y0, x1, y1, rgb(0x404040));
        }
        let hour_angle = (self.now.hour % 12) as f64 * 30.0 + self.now.minute as f64 * 0.5;
        let minute_angle = self.now.minute as f64 * 6.0 + self.now.second as f64 * 0.1;
        let second_angle = self.now.second as f64 * 6.0;
        hand(fb, cx, cy, hour_angle, r - 24, rgb(0x1F3864));
        hand(fb, cx, cy, minute_angle, r - 12, rgb(0x1F3864));
        hand(fb, cx, cy, second_angle, r - 8, rgb(0xC83232));
        fb.fill(Rect::new(cx - 2, cy - 2, 5, 5), rgb(0x1F3864));
    }
}

fn angle(degrees: f64) -> (f64, f64) {
    let rad = degrees.to_radians();
    (rad.sin(), rad.cos())
}

fn hand(fb: &mut Framebuffer, cx: i32, cy: i32, degrees: f64, length: i32, color: u32) {
    let (sin, cos) = angle(degrees);
    line(fb, cx, cy, cx + (sin * length as f64) as i32, cy - (cos * length as f64) as i32, color);
}

fn line(fb: &mut Framebuffer, x0: i32, y0: i32, x1: i32, y1: i32, color: u32) {
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let (mut err, mut x, mut y) = (dx + dy, x0, y0);
    loop {
        fb.set(x, y, color);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flyout_month_steps_and_texts() {
        let now = Moment { year: 2026, month: 12, day: 17, hour: 16, minute: 59, second: 32 };
        let mut flyout = ClockFlyout::new(now);
        assert_eq!(flyout.digital_text(), "4:59:32 PM");
        assert!(flyout.date_text().contains("December 17, 2026"), "{}", flyout.date_text());
        flyout.step_month(1);
        assert_eq!((flyout.shown_year, flyout.shown_month), (2027, 1));
        flyout.step_month(-2);
        assert_eq!((flyout.shown_year, flyout.shown_month), (2026, 11));
    }
}


impl Form for ClockFlyout {
    type Part = Part;

    fn title(&self) -> &str {
        "Clock"
    }
    fn size(&self) -> (i32, i32) {
        let (w, h) = ClockFlyout::size(self);
        (w + 16, h + window::CLIENT_Y + 8)
    }
    fn layout(&mut self, _fonts: &Fonts) {}
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let (w, _) = <Self as Form>::size(self);
        let icon = crate::games_explorer::program_icon(16);
        let buttons = [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close].map(|button| ButtonLook {
            button,
            rect: window::title_button_rect(w, button),
            pressed: self.pressed == Some(match button {
                TitleButton::Minimize => Part::Minimize,
                TitleButton::Maximize => Part::Maximize,
                _ => Part::Close,
            }),
            enabled: button != TitleButton::Maximize,
        });
        let frame = Frame { era: self.era, title: self.title(), active: self.active, icon: Some(&icon), buttons: &buttons };
        window::paint_frame(fb, theme, fonts, &frame);
        let mut content = Framebuffer::new(320, 300, 0);
        self.paint_content(&mut content, fonts);
        fb.blit(&content, 8, window::CLIENT_Y);
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        let (w, _) = <Self as Form>::size(self);
        for (button, part) in [(TitleButton::Minimize, Part::Minimize), (TitleButton::Maximize, Part::Maximize), (TitleButton::Close, Part::Close)] {
            if window::title_button_rect(w, button).contains(x, y) {
                return Some(part);
            }
        }
        let (cx, cy) = (x - 8, y - window::CLIENT_Y);
        if self.prev_rect().contains(cx, cy) {
            return Some(Part::PrevMonth);
        }
        if self.next_rect().contains(cx, cy) {
            return Some(Part::NextMonth);
        }
        if self.settings_rect().contains(cx, cy) {
            return Some(Part::Settings);
        }
        None
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        let (w, _) = <Self as Form>::size(self);
        let shift = |r: Rect| Rect::new(r.x + 8, r.y + window::CLIENT_Y, r.w, r.h);
        match part {
            Part::Icon => Some(Rect::new(5, 4, 16, 16)),
            Part::Minimize => Some(window::title_button_rect(w, TitleButton::Minimize)),
            Part::Maximize => Some(window::title_button_rect(w, TitleButton::Maximize)),
            Part::Close => Some(window::title_button_rect(w, TitleButton::Close)),
            Part::PrevMonth => Some(shift(self.prev_rect())),
            Part::NextMonth => Some(shift(self.next_rect())),
            Part::Settings => Some(shift(self.settings_rect())),
        }
    }
    fn enabled(&self, part: Part) -> bool {
        part != Part::Maximize
    }
    fn focus(&self) -> Part {
        self.focus
    }
    fn set_focus(&mut self, part: Part) {
        self.focus = part;
    }
    fn tab_stops(&self) -> Vec<Part> {
        vec![Part::PrevMonth, Part::NextMonth, Part::Settings]
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }
    fn set_active(&mut self, active: bool) {
        self.active = active;
    }
    fn show_keys(&mut self) {}
    fn enter(&self) -> Part {
        self.focus
    }
    fn escape(&self) -> Part {
        Part::Close
    }
    fn key(&mut self, key: Key, _mods: Mods) -> Option<Vec<Effect<Part>>> {
        match key {
            Key::Left => self.step_month(-1),
            Key::Right => self.step_month(1),
            Key::Enter | Key::Space => return Some(vec![Effect::Activate(self.focus)]),
            _ => return None,
        }
        Some(Vec::new())
    }
    fn typed(&mut self, _ch: char) -> Vec<Effect<Part>> {
        Vec::new()
    }
    fn access(&mut self, _ch: char) -> Vec<Effect<Part>> {
        Vec::new()
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        self.key(Key::Space, Mods::default()).unwrap_or_default()
    }
    fn press(&mut self, part: Option<Part>, _x: i32, _y: i32) -> Press<Part> {
        match part {
            Some(Part::Minimize | Part::Close | Part::PrevMonth | Part::NextMonth | Part::Settings) => Press::Hold(part.unwrap()),
            Some(Part::Icon) => Press::Act(Part::Icon),
            _ => Press::Nothing,
        }
    }
}
