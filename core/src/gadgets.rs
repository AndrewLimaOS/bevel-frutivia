//! Desktop gadgets for the Vista and 7 looks: the Vista Sidebar (a column docked to the
//! right edge of the work area, gadgets stacked in it, any of them draggable out onto the
//! desktop) and the Windows 7 gadgets (the same gadgets free on the desktop, no column).
//!
//! Clean-room recreation of the idea from its documented behaviour: an analogue clock, a
//! month calendar, a CPU/memory meter, a photo slideshow and a notes pad. All artwork is
//! drawn here by code into the framebuffer — no Microsoft assets, binaries or files are
//! used, and nothing here touches the disk or the system. The platform layer owns the
//! windows, the real clock, the real CPU/memory figures, the person's Pictures folder and
//! the state file; it hands this module plain values and writes back [`Gadgets::serialize`].
//!
//! Era artwork comes from the person's own era asset pack (the shared contract
//! in `era_assets`: extracted locally from their own Windows media, byte for
//! byte, manifest-pinned by SHA-256 and verified before use; no Microsoft asset
//! is ever committed or shipped). The host asks the pack for [`asset_name`],
//! [`sidebar_asset_name`] and [`sound_name`] in the era's folder
//! (`assets/vista/gadgets/...`, `assets/win7/gadgets/...`) and hands what it
//! finds to the painting; conversion happens only in memory at runtime.
//! Whatever is absent — or fails its fingerprint — falls back to the neutral
//! artwork drawn by code here, from measurements, never generated imagery.
//!
//! Painting is alpha-aware in the house style: a gadget is painted over black and over
//! white and the difference is its coverage (`fb::coverage`), so the glass panel, the
//! round clock face and the soft corners come out see-through on a layered window.
//! Anything that must be translucent therefore blends with what is already in the
//! framebuffer instead of replacing it (see `blend_rect`); opaque parts simply paint.

use crate::datetime::{Moment, days_in_month, weekday};
use crate::fb::{Framebuffer, Icon, Rect};
use crate::text;

/// Which look the gadgets belong to. Vista docks them in a Sidebar column; 7 leaves
/// them free on the desktop (the Sidebar itself was retired there).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GadgetEra {
    Vista,
    Seven,
}

/// The pack name of one gadget's era artwork (see the module note): a picture
/// the size of the gadget (140 wide; see [`GadgetKind::size`]), drawn
/// cover-cropped behind its working parts — the clock's face, the calendar's
/// and meter's panel, the slideshow's frame, the notes paper.
pub fn asset_name(kind: GadgetKind) -> &'static str {
    match kind {
        GadgetKind::Clock => "gadgets/clock",
        GadgetKind::Calendar => "gadgets/calendar",
        GadgetKind::CpuMeter => "gadgets/cpu",
        GadgetKind::Slideshow => "gadgets/slideshow",
        GadgetKind::Notes => "gadgets/notes",
    }
}

/// The Sidebar column's background picture in the pack (Vista only).
pub fn sidebar_asset_name() -> &'static str {
    "gadgets/sidebar"
}

/// A gadget sound in the pack: played when a gadget is closed or added, when
/// the pack provides it; silence otherwise. (No era played a sound for this,
/// so a faithful pack has none and the name exists only to honour one the
/// person deliberately adds — as with the switcher's sound.)
pub fn sound_name(event: GadgetSound) -> &'static str {
    match event {
        GadgetSound::Close => "gadgets/close",
        GadgetSound::Add => "gadgets/add",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GadgetSound {
    Close,
    Add,
}

/// The five gadgets, in the order a fresh Sidebar shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GadgetKind {
    Clock,
    Calendar,
    CpuMeter,
    Slideshow,
    Notes,
}

impl GadgetKind {
    pub const ALL: [GadgetKind; 5] = [
        GadgetKind::Clock,
        GadgetKind::Calendar,
        GadgetKind::CpuMeter,
        GadgetKind::Slideshow,
        GadgetKind::Notes,
    ];

    /// The name the state file and the log use.
    pub fn name(self) -> &'static str {
        match self {
            GadgetKind::Clock => "clock",
            GadgetKind::Calendar => "calendar",
            GadgetKind::CpuMeter => "cpu",
            GadgetKind::Slideshow => "slideshow",
            GadgetKind::Notes => "notes",
        }
    }

    pub fn from_name(name: &str) -> Option<GadgetKind> {
        GadgetKind::ALL.into_iter().find(|k| k.name() == name)
    }

    /// The gadget's own size at 1x, in pixels. The Sidebar column is a little wider
    /// than the gadgets it holds, as Vista's was.
    pub fn size(self) -> (i32, i32) {
        match self {
            GadgetKind::Clock => (GADGET_W, 140),
            GadgetKind::Calendar => (GADGET_W, 152),
            GadgetKind::CpuMeter => (GADGET_W, 140),
            GadgetKind::Slideshow => (GADGET_W, 112),
            GadgetKind::Notes => (GADGET_W, 140),
        }
    }
}

/// A gadget's width at 1x.
pub const GADGET_W: i32 = 140;
/// The Vista Sidebar column's width at 1x (the gadgets sit centred in it).
pub const SIDEBAR_W: i32 = 164;
/// The gap between two stacked gadgets in the Sidebar, and from the column's top.
pub const SIDEBAR_GAP: i32 = 12;
/// How close to the right edge a dragged gadget's centre must come for the Vista
/// Sidebar to take it back (pixels from the work area's right edge).
pub const DOCK_ZONE: i32 = SIDEBAR_W + 24;
/// The close button's square, at a gadget's top-right corner (shown on hover).
pub const CLOSE_SIZE: i32 = 18;

/// One gadget as the person left it: where, whether it shows, and its own small state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gadget {
    pub kind: GadgetKind,
    /// Top-left on the desktop (screen pixels of the primary monitor's work area
    /// space). For a gadget docked in the Vista Sidebar this is kept in step by
    /// [`Gadgets::layout`], so undocking starts from where it visibly is.
    pub x: i32,
    pub y: i32,
    pub visible: bool,
    /// Vista: docked in the Sidebar column. Always false under 7.
    pub in_sidebar: bool,
    /// Kept above other windows (7's "Always on top"; in the Sidebar the column
    /// itself decides, and this is ignored while docked).
    pub always_on_top: bool,
    /// Clock: show the second hand.
    pub show_seconds: bool,
    /// Slideshow: seconds each photo stays before the crossfade.
    pub slide_seconds: u32,
    /// Notes: the pad's text.
    pub note: String,
}

impl Gadget {
    fn new(kind: GadgetKind, x: i32, y: i32, in_sidebar: bool) -> Gadget {
        Gadget {
            kind,
            x,
            y,
            visible: true,
            in_sidebar,
            always_on_top: false,
            show_seconds: true,
            slide_seconds: 10,
            note: String::new(),
        }
    }

    pub fn rect(&self) -> Rect {
        let (w, h) = self.kind.size();
        Rect::new(self.x, self.y, w, h)
    }
}

/// The whole gadget set: whether gadgets are on at all, whether the Vista Sidebar
/// column shows, and the gadgets in stacking order (later = nearer the viewer, the
/// order a click raises them in; in the Sidebar it is also top-to-bottom order).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gadgets {
    pub enabled: bool,
    /// Vista only: the Sidebar column itself is shown. Gadgets dragged out of it
    /// stay on the desktop when the column hides, as Vista's did.
    pub sidebar_visible: bool,
    pub gadgets: Vec<Gadget>,
}

impl Gadgets {
    /// A fresh set for `era` in `work` (the primary monitor's work area): Vista gets
    /// clock, calendar and CPU meter stacked in the Sidebar (slideshow and notes
    /// present but hidden, one toggle away); 7 gets the same three free at the right
    /// edge where the Sidebar used to be.
    pub fn fresh(era: GadgetEra, work: Rect) -> Gadgets {
        let docked = era == GadgetEra::Vista;
        let x = work.right() - (SIDEBAR_W + GADGET_W) / 2;
        let mut y = work.y + SIDEBAR_GAP;
        let gadgets = GadgetKind::ALL
            .into_iter()
            .map(|kind| {
                let mut g = Gadget::new(kind, x, y, docked);
                g.visible = matches!(kind, GadgetKind::Clock | GadgetKind::Calendar | GadgetKind::CpuMeter);
                if g.visible {
                    y += kind.size().1 + SIDEBAR_GAP;
                }
                g
            })
            .collect();
        Gadgets { enabled: true, sidebar_visible: true, gadgets }
    }

    pub fn get(&self, kind: GadgetKind) -> Option<&Gadget> {
        self.gadgets.iter().find(|g| g.kind == kind)
    }

    pub fn get_mut(&mut self, kind: GadgetKind) -> Option<&mut Gadget> {
        self.gadgets.iter_mut().find(|g| g.kind == kind)
    }

    /// Shows or hides one gadget (the close button hides; the settings bring it back).
    pub fn set_visible(&mut self, kind: GadgetKind, visible: bool) {
        if let Some(g) = self.get_mut(kind) {
            g.visible = visible;
        }
    }

    /// A click on a free gadget raises it above the other free gadgets. Docked
    /// gadgets keep their Sidebar order (raising one would reshuffle the column).
    pub fn raise(&mut self, kind: GadgetKind) {
        if let Some(i) = self.gadgets.iter().position(|g| g.kind == kind && !g.in_sidebar) {
            let g = self.gadgets.remove(i);
            self.gadgets.push(g);
        }
    }

    /// The Sidebar column's rectangle in `work`, when it shows: the right edge, the
    /// work area's full height.
    pub fn sidebar_rect(&self, era: GadgetEra, work: Rect) -> Option<Rect> {
        (era == GadgetEra::Vista && self.enabled && self.sidebar_visible)
            .then(|| Rect::new(work.right() - SIDEBAR_W, work.y, SIDEBAR_W, work.h))
    }

    /// Where every visible gadget stands in `work`, in stacking order. Docked Vista
    /// gadgets are stacked from the column's top in list order (and their stored
    /// x/y is updated to match); free gadgets keep their own place, clamped so at
    /// least a grabbable strip stays inside the work area. Nothing shows while
    /// gadgets are off, and docked gadgets hide with their column.
    pub fn layout(&mut self, era: GadgetEra, work: Rect) -> Vec<(GadgetKind, Rect)> {
        if !self.enabled {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut stack_y = work.y + SIDEBAR_GAP;
        let column_x = work.right() - (SIDEBAR_W + GADGET_W) / 2;
        for g in &mut self.gadgets {
            if !g.visible {
                continue;
            }
            if era == GadgetEra::Vista && g.in_sidebar {
                if !self.sidebar_visible {
                    continue;
                }
                g.x = column_x;
                g.y = stack_y;
                stack_y += g.kind.size().1 + SIDEBAR_GAP;
            } else {
                let (w, _) = g.kind.size();
                g.x = g.x.clamp(work.x - w + 32, work.right() - 32);
                g.y = g.y.clamp(work.y, (work.bottom() - 24).max(work.y));
            }
            out.push((g.kind, g.rect()));
        }
        out
    }

    /// Drags `kind` so its top-left would be (`x`, `y`) in `work`. Under Vista,
    /// dragging a docked gadget left out of the column undocks it, and dragging a
    /// free gadget back into the dock zone (its centre within [`DOCK_ZONE`] of the
    /// right edge, column showing) docks it again at the end of the stack — Vista's
    /// own gesture. Under 7 the gadget simply moves. Returns whether it is docked
    /// after the move.
    pub fn drag_to(&mut self, era: GadgetEra, work: Rect, kind: GadgetKind, x: i32, y: i32) -> bool {
        let Some(i) = self.gadgets.iter().position(|g| g.kind == kind) else {
            return false;
        };
        if era == GadgetEra::Vista && self.sidebar_visible {
            let centre_from_right = work.right() - (x + GADGET_W / 2);
            let dock = centre_from_right <= DOCK_ZONE;
            if dock && !self.gadgets[i].in_sidebar {
                // Rejoining goes to the end of the stack, as Vista appended it.
                let mut g = self.gadgets.remove(i);
                g.in_sidebar = true;
                self.gadgets.push(g);
                return true;
            }
            if !dock {
                self.gadgets[i].in_sidebar = false;
            } else {
                return true; // still docked; the stack decides its place
            }
        } else {
            self.gadgets[i].in_sidebar = false;
        }
        self.gadgets[i].x = x;
        self.gadgets[i].y = y;
        false
    }

    // --- the state file -----------------------------------------------------

    /// The state as plain text, one gadget per line, forgiving to read back
    /// ([`Gadgets::parse`]). The host writes it into the program's data folder.
    pub fn serialize(&self) -> String {
        let yn = |b: bool| if b { "yes" } else { "no" };
        let mut out = String::from("# Bevel gadgets\n");
        out.push_str(&format!("enabled {}\n", yn(self.enabled)));
        out.push_str(&format!("sidebar {}\n", yn(self.sidebar_visible)));
        for g in &self.gadgets {
            out.push_str(&format!(
                "gadget {} x={} y={} visible={} docked={} top={} seconds={} slide={}",
                g.kind.name(),
                g.x,
                g.y,
                yn(g.visible),
                yn(g.in_sidebar),
                yn(g.always_on_top),
                yn(g.show_seconds),
                g.slide_seconds,
            ));
            if !g.note.is_empty() {
                out.push_str(&format!(" note={}", escape(&g.note)));
            }
            out.push('\n');
        }
        out
    }

    /// Reads [`Gadgets::serialize`]'s text back. Forgiving like the notes file:
    /// unknown lines, comments, blank lines, CRLF and a byte-order mark are skipped,
    /// a malformed field falls back to its default, a gadget named twice keeps the
    /// first, and gadgets the file never mentions are added hidden at the origin
    /// (the host's first layout places them). Returns the set and how many lines
    /// were skipped whole, so a host can log a damaged file.
    pub fn parse(text: &str) -> (Gadgets, usize) {
        let mut gadgets = Gadgets { enabled: true, sidebar_visible: true, gadgets: Vec::new() };
        let mut skipped = 0;
        for raw in text.trim_start_matches('\u{feff}').lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut words = line.split_whitespace();
            match words.next() {
                Some("enabled") => gadgets.enabled = words.next() != Some("no"),
                Some("sidebar") => gadgets.sidebar_visible = words.next() != Some("no"),
                Some("gadget") => {
                    let Some(kind) = words.next().and_then(GadgetKind::from_name) else {
                        skipped += 1;
                        continue;
                    };
                    if gadgets.get(kind).is_some() {
                        skipped += 1;
                        continue;
                    }
                    let mut g = Gadget::new(kind, 0, 0, false);
                    // `note=` runs to the end of the line (its escapes carry the
                    // spaces), so split it off before the key=value words.
                    let (head, note) = match line.split_once(" note=") {
                        Some((head, note)) => (head, Some(note)),
                        None => (line, None),
                    };
                    for word in head.split_whitespace().skip(2) {
                        let Some((key, value)) = word.split_once('=') else { continue };
                        match key {
                            "x" => g.x = value.parse().unwrap_or(g.x),
                            "y" => g.y = value.parse().unwrap_or(g.y),
                            "visible" => g.visible = value != "no",
                            "docked" => g.in_sidebar = value == "yes",
                            "top" => g.always_on_top = value == "yes",
                            "seconds" => g.show_seconds = value != "no",
                            "slide" => g.slide_seconds = value.parse::<u32>().unwrap_or(10).clamp(2, 3600),
                            _ => {}
                        }
                    }
                    if let Some(note) = note {
                        g.note = unescape(note.trim());
                    }
                    gadgets.gadgets.push(g);
                }
                _ => skipped += 1,
            }
        }
        for kind in GadgetKind::ALL {
            if gadgets.get(kind).is_none() {
                let mut g = Gadget::new(kind, 0, 0, false);
                g.visible = false;
                gadgets.gadgets.push(g);
            }
        }
        (gadgets, skipped)
    }
}

/// Escapes a note for one state-file line: backslash first, then the line breaks.
fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\r', "\\r").replace('\n', "\\n")
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

// --- the clock --------------------------------------------------------------

/// Where the clock's hands point, as turns of the dial clockwise from twelve
/// (0.25 is three o'clock). The hour hand creeps with the minutes, the minute hand
/// with the seconds, as a real clock's do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hands {
    pub hour: f32,
    pub minute: f32,
    pub second: f32,
}

pub fn hands(m: Moment) -> Hands {
    let second = m.second as f32 / 60.0;
    let minute = (m.minute as f32 + second) / 60.0;
    let hour = ((m.hour % 12) as f32 + minute) / 12.0;
    Hands { hour, minute, second }
}

/// The end of a hand of `length` pointing `turns` round the dial from `centre`.
pub fn hand_end(centre: (f32, f32), length: f32, turns: f32) -> (f32, f32) {
    let angle = turns * std::f32::consts::TAU;
    (centre.0 + length * angle.sin(), centre.1 - length * angle.cos())
}

// --- the calendar -----------------------------------------------------------

/// A month calendar: the month on show (navigable away from today, as Vista's
/// gadget allowed) and today itself, for the highlight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Calendar {
    pub shown_year: i32,
    /// 1 to 12.
    pub shown_month: u32,
    pub today: (i32, u32, u32),
}

impl Calendar {
    pub fn new(today: Moment) -> Calendar {
        Calendar { shown_year: today.year, shown_month: today.month, today: (today.year, today.month, today.day) }
    }

    /// Moves the shown month by `delta` months (the chevrons pass ±1), the year
    /// rolling over; clamped to the years the rest of the program speaks of.
    pub fn step_month(&mut self, delta: i32) {
        let total = (self.shown_year * 12 + self.shown_month as i32 - 1 + delta).clamp(1980 * 12, 2099 * 12 + 11);
        self.shown_year = total.div_euclid(12);
        self.shown_month = (total.rem_euclid(12) + 1) as u32;
    }

    pub fn go_today(&mut self) {
        self.shown_year = self.today.0;
        self.shown_month = self.today.1;
    }

    pub fn showing_today(&self) -> bool {
        (self.shown_year, self.shown_month) == (self.today.0, self.today.1)
    }

    /// The 6×7 grid, Sunday first: each cell's day number, whether it belongs to
    /// the shown month (the neighbouring months fill the edges, dimmed), and
    /// whether it is today.
    pub fn grid(&self) -> [CalCell; 42] {
        let first_weekday = weekday(self.shown_year, self.shown_month, 1) as i32;
        let this = days_in_month(self.shown_year, self.shown_month) as i32;
        let (py, pm) = if self.shown_month == 1 { (self.shown_year - 1, 12) } else { (self.shown_year, self.shown_month - 1) };
        let prev = days_in_month(py, pm) as i32;
        std::array::from_fn(|i| {
            let n = i as i32 - first_weekday + 1;
            let (day, in_month) = if n < 1 {
                ((prev + n) as u32, false)
            } else if n > this {
                ((n - this) as u32, false)
            } else {
                (n as u32, true)
            };
            CalCell {
                day,
                in_month,
                is_today: in_month && self.showing_today() && day == self.today.2,
            }
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalCell {
    pub day: u32,
    pub in_month: bool,
    pub is_today: bool,
}

pub const MONTH_NAMES: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];
pub const WEEKDAY_INITIALS: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];

// --- the CPU / memory meter -------------------------------------------------

/// How many samples the meter's history keeps (one a second: a minute of bars).
pub const HISTORY: usize = 60;

/// The meter's memory: a ring of recent CPU and memory percentages (0..=100),
/// oldest first when read back. The host feeds it real figures once a second.
#[derive(Clone, Debug)]
pub struct Meter {
    cpu: [u8; HISTORY],
    mem: [u8; HISTORY],
    /// How many samples have ever been pushed (the ring's write head is this % HISTORY).
    pushed: usize,
}

impl Default for Meter {
    fn default() -> Meter {
        Meter { cpu: [0; HISTORY], mem: [0; HISTORY], pushed: 0 }
    }
}

impl Meter {
    pub fn push(&mut self, cpu_percent: f32, mem_percent: f32) {
        let slot = self.pushed % HISTORY;
        self.cpu[slot] = cpu_percent.clamp(0.0, 100.0).round() as u8;
        self.mem[slot] = mem_percent.clamp(0.0, 100.0).round() as u8;
        self.pushed += 1;
    }

    /// The newest sample, (cpu, memory); (0, 0) before the first.
    pub fn latest(&self) -> (u8, u8) {
        if self.pushed == 0 {
            return (0, 0);
        }
        let slot = (self.pushed - 1) % HISTORY;
        (self.cpu[slot], self.mem[slot])
    }

    /// The kept samples oldest first, at most [`HISTORY`] of them.
    pub fn history(&self) -> Vec<(u8, u8)> {
        let kept = self.pushed.min(HISTORY);
        (0..kept)
            .map(|i| {
                let slot = (self.pushed - kept + i) % HISTORY;
                (self.cpu[slot], self.mem[slot])
            })
            .collect()
    }

    /// The mean CPU over the kept samples (0 before the first).
    pub fn cpu_average(&self) -> f32 {
        let h = self.history();
        if h.is_empty() {
            0.0
        } else {
            h.iter().map(|&(c, _)| f32::from(c)).sum::<f32>() / h.len() as f32
        }
    }
}

/// Where a gauge needle points for `percent`, as turns clockwise from twelve:
/// the dial sweeps 240°, from -120° (empty) to +120° (full), like Vista's meter.
pub fn needle_turns(percent: f32) -> f32 {
    (percent.clamp(0.0, 100.0) / 100.0 * 240.0 - 120.0) / 360.0
}

// --- the slideshow ----------------------------------------------------------

/// How long a crossfade between two photos lasts.
pub const FADE_MS: u32 = 800;

/// The slideshow's place in its photos: which one shows, how long it has shown,
/// and the crossfade into the next. The host owns the photos themselves (the
/// person's Pictures folder) and tells this how many there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slideshow {
    pub count: usize,
    pub index: usize,
    /// Milliseconds the current photo has been up (the fade runs inside the
    /// interval's last [`FADE_MS`], so a photo is fully itself, then melts).
    pub elapsed_ms: u32,
    pub interval_ms: u32,
}

impl Slideshow {
    pub fn new(count: usize, interval_ms: u32) -> Slideshow {
        Slideshow { count, index: 0, elapsed_ms: 0, interval_ms: interval_ms.max(FADE_MS + 200) }
    }

    /// The photo after the current one (wrapping), if there is another.
    pub fn next_index(&self) -> Option<usize> {
        (self.count > 1).then(|| (self.index + 1) % self.count)
    }

    /// How far the crossfade into the next photo has come, 0..=1 (0 while the
    /// current photo simply stands).
    pub fn fade(&self) -> f32 {
        if self.count <= 1 {
            return 0.0;
        }
        let fade_start = self.interval_ms.saturating_sub(FADE_MS);
        ((self.elapsed_ms.saturating_sub(fade_start)) as f32 / FADE_MS as f32).clamp(0.0, 1.0)
    }

    /// Time passes. Crossing the interval moves to the next photo, however many
    /// intervals were slept through.
    pub fn advance(&mut self, dt_ms: u32) {
        if self.count == 0 {
            return;
        }
        self.elapsed_ms += dt_ms;
        while self.elapsed_ms >= self.interval_ms {
            self.elapsed_ms -= self.interval_ms;
            self.index = (self.index + 1) % self.count;
        }
    }

    /// A click steps to the next photo at once (no fade left hanging).
    pub fn step(&mut self, delta: i32) {
        if self.count == 0 {
            return;
        }
        self.index = (self.index as i32 + delta).rem_euclid(self.count as i32) as usize;
        self.elapsed_ms = 0;
    }

    /// The photo list changed under it (the folder was re-read): keep the place
    /// where it still exists.
    pub fn set_count(&mut self, count: usize) {
        self.count = count;
        if count == 0 {
            self.index = 0;
            self.elapsed_ms = 0;
        } else {
            self.index = self.index.min(count - 1);
        }
    }
}

// --- painting ---------------------------------------------------------------

/// What one gadget's painting needs from the host at this instant. Only the fields
/// of the kind being painted are read.
pub struct GadgetView<'a> {
    pub now: Moment,
    pub calendar: &'a Calendar,
    pub meter: &'a Meter,
    /// The slideshow's current photo and the one fading in, already decoded and
    /// downscaled by the host; either may be missing (an empty Pictures folder
    /// paints the drawn placeholder instead).
    pub photo: Option<&'a Icon>,
    pub photo_next: Option<&'a Icon>,
    pub slideshow: &'a Slideshow,
    /// The pointer is over the gadget: the close button shows (Vista/7 showed it
    /// only then, so the desktop stayed clean).
    pub hover: bool,
    /// The era artwork from the person's asset pack for this gadget
    /// ([`asset_name`]), when present: drawn cover-cropped over the whole gadget
    /// behind the hands, numbers, needle, photo or text. `None` paints the
    /// neutral code-drawn panel instead.
    pub background: Option<&'a Icon>,
}

const INK: u32 = 0xFFFF_FFFF;
const DIM: u32 = 0xFFB8_C4CE;
const GLASS: u32 = 0xFF1C2A36;
const GLASS_ALPHA: u32 = 150;
const EDGE: u32 = 0xFF9FB6C4;

/// The close button's square inside a gadget painted at `r` (its top-right corner,
/// half over the edge as 7 drew it — kept inside here so the layered window's
/// picture need not grow).
pub fn close_rect(r: Rect) -> Rect {
    Rect::new(r.right() - CLOSE_SIZE - 2, r.y + 2, CLOSE_SIZE, CLOSE_SIZE)
}

/// What a click at (`x`, `y`) inside gadget `kind` painted at `r` means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GadgetHit {
    /// The close button (only while hovering, when it is drawn).
    Close,
    /// The calendar's month chevrons: -1 or +1 month.
    StepMonth(i32),
    /// The slideshow's photo: step to the next.
    NextPhoto,
    /// Anywhere else: the drag handle (the whole gadget drags, as Vista's did).
    Drag,
    /// Outside the gadget.
    Outside,
}

pub fn hit(kind: GadgetKind, r: Rect, x: i32, y: i32, hover: bool) -> GadgetHit {
    if !r.contains(x, y) {
        return GadgetHit::Outside;
    }
    if hover && close_rect(r).contains(x, y) {
        return GadgetHit::Close;
    }
    match kind {
        GadgetKind::Calendar => {
            let (prev, next) = chevron_rects(r);
            if prev.contains(x, y) {
                GadgetHit::StepMonth(-1)
            } else if next.contains(x, y) {
                GadgetHit::StepMonth(1)
            } else {
                GadgetHit::Drag
            }
        }
        GadgetKind::Slideshow => GadgetHit::NextPhoto,
        _ => GadgetHit::Drag,
    }
}

fn chevron_rects(r: Rect) -> (Rect, Rect) {
    (Rect::new(r.x + 4, r.y + 4, 20, 20), Rect::new(r.right() - 24 - CLOSE_SIZE, r.y + 4, 20, 20))
}

/// Paints the Vista Sidebar column's glass behind the docked gadgets: a dark
/// translucent sheet with a lit left edge, drawn by code. `r` is the column.
pub fn paint_sidebar(fb: &mut Framebuffer, r: Rect) {
    paint_sidebar_with(fb, r, None);
}

/// The Sidebar column with the pack's background picture ([`sidebar_asset_name`])
/// when present, the code-drawn glass otherwise. The lit left edge stays either
/// way, so the column reads as a column over any wallpaper.
pub fn paint_sidebar_with(fb: &mut Framebuffer, r: Rect, background: Option<&Icon>) {
    if let Some(bg) = background {
        cover(fb, r, bg, None);
        blend_rect(fb, Rect::new(r.x, r.y, 1, r.h), EDGE, 140);
        blend_rect(fb, Rect::new(r.x + 1, r.y, 1, r.h), 0xFF0A1218, 90);
        return;
    }
    blend_rect(fb, r, GLASS, 110);
    // A soft vertical sheen: lighter toward the top, as the glass caught the light.
    for y in r.y..r.y + r.h.min(220) {
        let a = 36u32.saturating_sub((y - r.y) as u32 / 7);
        if a > 0 {
            blend_rect(fb, Rect::new(r.x, y, r.w, 1), 0xFFCFE4F2, a);
        }
    }
    blend_rect(fb, Rect::new(r.x, r.y, 1, r.h), EDGE, 140);
    blend_rect(fb, Rect::new(r.x + 1, r.y, 1, r.h), 0xFF0A1218, 90);
}

/// Paints one gadget at `r` (its own size; see [`GadgetKind::size`]).
pub fn paint_gadget(fb: &mut Framebuffer, era: GadgetEra, gadget: &Gadget, r: Rect, view: &GadgetView) {
    match gadget.kind {
        GadgetKind::Clock => paint_clock(fb, gadget, r, view),
        GadgetKind::Calendar => paint_calendar(fb, r, view),
        GadgetKind::CpuMeter => paint_meter(fb, r, view),
        GadgetKind::Slideshow => paint_slideshow(fb, r, view),
        GadgetKind::Notes => paint_notes(fb, r, gadget, view.background),
    }
    let _ = era; // both eras wear the same glass; the column is Vista's alone
    if view.hover {
        paint_close(fb, close_rect(r));
    }
}

fn paint_close(fb: &mut Framebuffer, r: Rect) {
    blend_rounded(fb, r, 4, 0xFF8E1F1F, 225);
    let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
    for d in -3..=3 {
        fb.set(cx + d, cy + d, INK);
        fb.set(cx + d, cy - d, INK);
    }
}

/// The glass panel every gadget but the notes sits on: rounded, translucent,
/// a lit top edge. In the Sidebar the column already darkens behind it, so the
/// panel stays light there too — the same painting serves both.
fn panel(fb: &mut Framebuffer, r: Rect, background: Option<&Icon>) {
    match background {
        Some(bg) => cover(fb, r, bg, None),
        None => {
            blend_rounded(fb, r, 8, GLASS, GLASS_ALPHA);
            blend_rect(fb, Rect::new(r.x + 8, r.y, r.w - 16, 1), EDGE, 120);
        }
    }
}

fn paint_clock(fb: &mut Framebuffer, gadget: &Gadget, r: Rect, view: &GadgetView) {
    panel(fb, r, view.background);
    let centre = (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0 - 8.0);
    let radius = (r.w.min(r.h) as f32) / 2.0 - 14.0;
    // The face: a pale disc with a darker rim, drawn pixel by pixel so its edge
    // anti-aliases into the glass (coverage does the rest on the layered window).
    // With pack artwork the picture is the face and only the hands are ours.
    if view.background.is_none() {
        disc(fb, centre, radius + 3.0, 0xFF2E4252, 255);
        disc(fb, centre, radius, 0xFFF2F5F7, 255);
    }
    // Hour ticks: long at the quarters, short between.
    for hour in 0..12 {
        let turns = hour as f32 / 12.0;
        let inner = if hour % 3 == 0 { radius - 11.0 } else { radius - 7.0 };
        let a = hand_end(centre, inner, turns);
        let b = hand_end(centre, radius - 3.0, turns);
        line(fb, a, b, if hour % 3 == 0 { 3 } else { 2 }, 0xFF33424F);
    }
    let hands = hands(view.now);
    let tail = |turns: f32, len: f32| hand_end(centre, -len, turns);
    line(fb, tail(hands.hour, 8.0), hand_end(centre, radius * 0.52, hands.hour), 5, 0xFF1E2A33);
    line(fb, tail(hands.minute, 10.0), hand_end(centre, radius * 0.78, hands.minute), 4, 0xFF1E2A33);
    if gadget.show_seconds {
        line(fb, tail(hands.second, 14.0), hand_end(centre, radius * 0.86, hands.second), 2, 0xFFC0392B);
    }
    disc(fb, centre, 4.0, 0xFF1E2A33, 255);
    disc(fb, centre, 1.8, 0xFFC0392B, 255);
    // The date under the dial, small, as the gadget's name plate.
    let font = text::segoe(12, false);
    let label = format!("{} {}", MONTH_NAMES[(view.now.month.clamp(1, 12) - 1) as usize], view.now.day);
    let w = font.measure(&label);
    font.draw(fb, r.x + (r.w - w) / 2, r.bottom() - font.height - 3, &label, DIM);
}

fn paint_calendar(fb: &mut Framebuffer, r: Rect, view: &GadgetView) {
    panel(fb, r, view.background);
    let cal = view.calendar;
    let title_font = text::segoe_bold(15);
    let font = text::segoe(12, false);
    let title = format!("{} {}", MONTH_NAMES[(cal.shown_month.clamp(1, 12) - 1) as usize], cal.shown_year);
    let w = title_font.measure(&title);
    title_font.draw(fb, r.x + (r.w - w) / 2, r.y + 5, &title, INK);
    // Chevrons.
    let (prev, next) = chevron_rects(r);
    for (rect, dir) in [(prev, -1.0f32), (next, 1.0f32)] {
        let (cx, cy) = (rect.x as f32 + 10.0, rect.y as f32 + 10.0);
        line(fb, (cx - 3.0 * dir, cy - 5.0), (cx + 3.0 * dir, cy), 2, DIM);
        line(fb, (cx + 3.0 * dir, cy), (cx - 3.0 * dir, cy + 5.0), 2, DIM);
    }
    let grid_x = r.x + 8;
    let grid_y = r.y + 30;
    let cell_w = (r.w - 16) / 7;
    let cell_h = (r.h - 38) / 7;
    for (i, name) in WEEKDAY_INITIALS.iter().enumerate() {
        let w = font.measure(name);
        font.draw(fb, grid_x + i as i32 * cell_w + (cell_w - w) / 2, grid_y, name, DIM);
    }
    for (i, cell) in cal.grid().into_iter().enumerate() {
        let cx = grid_x + (i % 7) as i32 * cell_w;
        let cy = grid_y + cell_h + (i / 7) as i32 * cell_h;
        if cell.is_today {
            blend_rounded(fb, Rect::new(cx + 1, cy, cell_w - 2, cell_h - 1), 4, 0xFF2E7FC2, 235);
        }
        let label = cell.day.to_string();
        let w = font.measure(&label);
        let ink = if cell.is_today {
            INK
        } else if cell.in_month {
            0xFFE8EEF2
        } else {
            0xFF71808C
        };
        font.draw(fb, cx + (cell_w - w) / 2, cy + (cell_h - font.height) / 2, &label, ink);
    }
}

fn paint_meter(fb: &mut Framebuffer, r: Rect, view: &GadgetView) {
    panel(fb, r, view.background);
    let (cpu, mem) = view.meter.latest();
    let centre = (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + 58.0);
    let radius = 44.0;
    disc(fb, centre, radius + 3.0, 0xFF2E4252, 255);
    disc(fb, centre, radius, 0xFF16222C, 255);
    // Dial ticks every 10%, numbers at 0/50/100 kept off (the % readout says it).
    for step in 0..=10 {
        let turns = needle_turns(step as f32 * 10.0);
        let a = hand_end(centre, radius - if step % 5 == 0 { 10.0 } else { 6.0 }, turns);
        let b = hand_end(centre, radius - 2.0, turns);
        line(fb, a, b, 2, if step >= 9 { 0xFFE0664D } else { DIM });
    }
    // The filled sweep up to the needle, in the meter's green-to-amber.
    for step in 0..=(cpu as i32) {
        let turns = needle_turns(step as f32);
        let p = hand_end(centre, radius - 13.0, turns);
        disc(fb, p, 2.2, if step >= 85 { 0xFFE0664D } else { 0xFF7FC24D }, 255);
    }
    let needle = hand_end(centre, radius - 8.0, needle_turns(f32::from(cpu)));
    line(fb, hand_end(centre, -8.0, needle_turns(f32::from(cpu))), needle, 3, INK);
    disc(fb, centre, 4.0, 0xFF39434C, 255);
    let font = text::segoe(12, false);
    let bold = text::segoe_bold(15);
    let label = format!("CPU {cpu}%");
    let w = bold.measure(&label);
    bold.draw(fb, r.x + (r.w - w) / 2, r.y + 84, &label, INK);
    // Memory bar.
    let bar = Rect::new(r.x + 14, r.y + 106, r.w - 28, 8);
    blend_rounded(fb, bar, 3, 0xFF0C141B, 220);
    let filled = (bar.w * i32::from(mem)) / 100;
    if filled > 0 {
        blend_rounded(fb, Rect::new(bar.x, bar.y, filled, bar.h), 3, 0xFF4DA3C2, 255);
    }
    let label = format!("RAM {mem}%");
    let w = font.measure(&label);
    font.draw(fb, r.x + (r.w - w) / 2, bar.bottom() + 2, &label, DIM);
    // The minute of CPU history as small bars along the bottom edge.
    let history = view.meter.history();
    if !history.is_empty() {
        let base = r.bottom() - 4;
        let span = r.w - 16;
        for (i, &(c, _)) in history.iter().enumerate() {
            let x = r.x + 8 + (i as i32 * span) / HISTORY as i32;
            let h = (i32::from(c) * 10) / 100;
            if h > 0 {
                blend_rect(fb, Rect::new(x, base - h, 1, h), 0xFF7FC24D, 160);
            }
        }
    }
}

fn paint_slideshow(fb: &mut Framebuffer, r: Rect, view: &GadgetView) {
    // A white photo frame, slightly larger than the picture, as the gadget wore
    // (or the pack's frame picture behind the photo).
    match view.background {
        Some(bg) => cover(fb, r, bg, None),
        None => blend_rounded(fb, r, 4, 0xFFF4F6F8, 255),
    }
    let pic = r.inset(6, 6, 6, 18);
    match view.photo {
        Some(photo) => {
            cover(fb, pic, photo, None);
            if let (Some(next), fade) = (view.photo_next, view.slideshow.fade()) {
                if fade > 0.0 {
                    cover(fb, pic, next, Some(fade));
                }
            }
        }
        None => paint_placeholder(fb, pic),
    }
    let font = text::segoe(12, false);
    let label = if view.slideshow.count == 0 {
        "No pictures".to_string()
    } else {
        format!("{} / {}", view.slideshow.index + 1, view.slideshow.count)
    };
    let w = font.measure(&label);
    font.draw(fb, r.x + (r.w - w) / 2, r.bottom() - font.height - 1, &label, 0xFF4A565F);
}

/// The drawn stand-in when the Pictures folder has nothing to show: a small
/// landscape by code (sky, sun, hills), never a stock picture.
fn paint_placeholder(fb: &mut Framebuffer, r: Rect) {
    for y in 0..r.h {
        let t = y as u32 * 255 / r.h.max(1) as u32;
        let sky = 0xFF00_0000 | ((0x8E + t / 4) << 16) | ((0xC8 - t / 6) << 8) | 0xE8;
        fb.fill(Rect::new(r.x, r.y + y, r.w, 1), sky);
    }
    disc(fb, (r.x as f32 + r.w as f32 * 0.74, r.y as f32 + r.h as f32 * 0.3), 11.0, 0xFFF6D97B, 255);
    for x in 0..r.w {
        let fx = x as f32 / r.w.max(1) as f32;
        let hill = (0.62 + 0.16 * (fx * 5.1).sin()) * r.h as f32;
        let top = r.y + hill as i32;
        fb.fill(Rect::new(r.x + x, top, 1, r.bottom() - top), 0xFF5E9464);
    }
}

/// Draws `photo` covering `r` (centre-cropped, as the gadget filled its frame),
/// optionally at `alpha` of full over what is there (the crossfade's incoming
/// photo). Nearest-neighbour: the host downscales decoded photos near gadget size,
/// so this stays a light touch-up rather than the main resize.
fn cover(fb: &mut Framebuffer, r: Rect, photo: &Icon, alpha: Option<f32>) {
    if photo.width <= 0 || photo.height <= 0 || r.w <= 0 || r.h <= 0 {
        return;
    }
    // The source rectangle with r's aspect, centred.
    let (mut sw, mut sh) = (photo.width as f32, photo.height as f32);
    if sw / sh > r.w as f32 / r.h as f32 {
        sw = sh * r.w as f32 / r.h as f32;
    } else {
        sh = sw * r.h as f32 / r.w as f32;
    }
    let (sx0, sy0) = ((photo.width as f32 - sw) / 2.0, (photo.height as f32 - sh) / 2.0);
    for y in 0..r.h {
        let sy = (sy0 + (y as f32 + 0.5) * sh / r.h as f32) as i32;
        for x in 0..r.w {
            let sx = (sx0 + (x as f32 + 0.5) * sw / r.w as f32) as i32;
            let src = photo.pixels[(sy.clamp(0, photo.height - 1) * photo.width + sx.clamp(0, photo.width - 1)) as usize];
            match alpha {
                None => fb.set(r.x + x, r.y + y, 0xFF00_0000 | (src & 0x00FF_FFFF)),
                Some(a) => blend_pixel(fb, r.x + x, r.y + y, src, (a.clamp(0.0, 1.0) * 255.0) as u32),
            }
        }
    }
}

fn paint_notes(fb: &mut Framebuffer, r: Rect, gadget: &Gadget, background: Option<&Icon>) {
    // The yellow pad: paper, a darker header strip, ruled lines, the text
    // (or the pack's paper picture under the same text).
    match background {
        Some(bg) => cover(fb, r, bg, None),
        None => {
            blend_rounded(fb, r, 3, 0xFFFFF3A6, 255);
            blend_rect(fb, Rect::new(r.x + 3, r.y, r.w - 6, 18), 0xFFF2DE7E, 255);
        }
    }
    let font = text::segoe(12, false);
    font.draw(fb, r.x + 8, r.y + 2, "Notes", 0xFF6B5E1E);
    let ink = 0xFF3A3418;
    let line_h = font.height + 3;
    let mut y = r.y + 22;
    for raw in gadget.note.lines() {
        for line in wrap(&font, raw, r.w - 16) {
            if y + font.height > r.bottom() - 4 {
                return;
            }
            font.draw(fb, r.x + 8, y, &line, ink);
            y += line_h;
            blend_rect(fb, Rect::new(r.x + 6, y - 2, r.w - 12, 1), 0xFFD9C96A, 160);
        }
    }
    if gadget.note.trim().is_empty() {
        font.draw(fb, r.x + 8, y, "Click to write...", 0xFF9A8C4A);
    }
}

/// Wraps one line of text to `max_w` pixels at word boundaries (a word longer
/// than the pad is cut where it must be).
fn wrap(font: &text::Font, line: &str, max_w: i32) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for word in line.split_whitespace() {
        let trial = if current.is_empty() { word.to_string() } else { format!("{current} {word}") };
        if font.measure(&trial) <= max_w || current.is_empty() {
            current = trial;
        } else {
            out.push(std::mem::take(&mut current));
            current = word.to_string();
        }
        while font.measure(&current) > max_w && current.chars().count() > 1 {
            let first = current.chars().next().map(char::len_utf8).unwrap_or(1);
            let cut = current
                .char_indices()
                .take_while(|(i, _)| font.measure(&current[..*i]) <= max_w)
                .last()
                .map(|(i, _)| i)
                .unwrap_or(first)
                .max(first);
            out.push(current[..cut].to_string());
            current = current[cut..].to_string();
        }
    }
    out.push(current);
    out
}

// --- small drawing helpers (all alpha-blending, for the coverage trick) ------

/// `color` at `alpha`/255 over what the framebuffer holds at (x, y).
fn blend_pixel(fb: &mut Framebuffer, x: i32, y: i32, color: u32, alpha: u32) {
    if x < 0 || y < 0 || x >= fb.width || y >= fb.height || alpha == 0 {
        return;
    }
    if alpha >= 255 {
        fb.set(x, y, 0xFF00_0000 | (color & 0x00FF_FFFF));
        return;
    }
    let dst = fb.get(x, y);
    let channel = |shift: u32| {
        let (s, d) = ((color >> shift) & 0xFF, (dst >> shift) & 0xFF);
        (s * alpha + d * (255 - alpha) + 127) / 255
    };
    fb.set(x, y, 0xFF00_0000 | (channel(16) << 16) | (channel(8) << 8) | channel(0));
}

fn blend_rect(fb: &mut Framebuffer, r: Rect, color: u32, alpha: u32) {
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            blend_pixel(fb, x, y, color, alpha);
        }
    }
}

/// A rounded rectangle: pixels outside the corner arcs are left alone, the arc's
/// edge pixels blend by their distance (a cheap anti-alias the coverage keeps).
fn blend_rounded(fb: &mut Framebuffer, r: Rect, radius: i32, color: u32, alpha: u32) {
    let rad = radius.min(r.w / 2).min(r.h / 2).max(0) as f32;
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let dx = (r.x as f32 + rad - x as f32 - 0.5).max(x as f32 + 0.5 - (r.right() as f32 - rad)).max(0.0);
            let dy = (r.y as f32 + rad - y as f32 - 0.5).max(y as f32 + 0.5 - (r.bottom() as f32 - rad)).max(0.0);
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= rad - 0.5 {
                blend_pixel(fb, x, y, color, alpha);
            } else if dist < rad + 0.5 {
                let cover = (rad + 0.5 - dist).clamp(0.0, 1.0);
                blend_pixel(fb, x, y, color, (alpha as f32 * cover) as u32);
            }
        }
    }
}

/// A filled disc with an anti-aliased edge.
fn disc(fb: &mut Framebuffer, centre: (f32, f32), radius: f32, color: u32, alpha: u32) {
    if alpha == 0 || radius <= 0.0 {
        return;
    }
    let (x0, x1) = ((centre.0 - radius - 1.0) as i32, (centre.0 + radius + 1.0) as i32);
    let (y0, y1) = ((centre.1 - radius - 1.0) as i32, (centre.1 + radius + 1.0) as i32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f32 + 0.5 - centre.0, y as f32 + 0.5 - centre.1);
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= radius - 0.5 {
                blend_pixel(fb, x, y, color, alpha);
            } else if dist < radius + 0.5 {
                let cover = (radius + 0.5 - dist).clamp(0.0, 1.0);
                blend_pixel(fb, x, y, color, (alpha as f32 * cover) as u32);
            }
        }
    }
}

/// A thick line from `a` to `b` (round brush of `width` pixels), opaque.
fn line(fb: &mut Framebuffer, a: (f32, f32), b: (f32, f32), width: i32, color: u32) {
    let length = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let steps = (length.ceil() as i32).max(1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        disc(fb, p, width as f32 / 2.0, color, 255);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(hour: u32, minute: u32, second: u32) -> Moment {
        Moment { year: 2026, month: 12, day: 16, hour, minute, second }
    }

    #[test]
    fn clock_hands_point_where_a_clock_points() {
        let midnight = hands(moment(0, 0, 0));
        assert_eq!(midnight, Hands { hour: 0.0, minute: 0.0, second: 0.0 });
        let three = hands(moment(3, 0, 0));
        assert!((three.hour - 0.25).abs() < 1e-6);
        // 6:30: the hour hand is halfway from 6 to 7, the minute hand points down.
        let half = hands(moment(6, 30, 0));
        assert!((half.hour - 6.5 / 12.0).abs() < 1e-6);
        assert!((half.minute - 0.5).abs() < 1e-6);
        // 23:59:59 is nearly twelve again, never past it.
        let late = hands(moment(23, 59, 59));
        assert!(late.hour < 1.0 && late.hour > 0.99);
        // Ends: twelve is up, three is right, six is down.
        assert_eq!(hand_end((50.0, 50.0), 40.0, 0.0), (50.0, 10.0));
        let (x, y) = hand_end((50.0, 50.0), 40.0, 0.25);
        assert!((x - 90.0).abs() < 1e-4 && (y - 50.0).abs() < 1e-4);
        let (x, y) = hand_end((50.0, 50.0), 40.0, 0.5);
        assert!((x - 50.0).abs() < 1e-4 && (y - 90.0).abs() < 1e-4);
    }

    #[test]
    fn calendar_grid_and_navigation() {
        // 16 December 2026 was a Wednesday; December 2026 starts on a Tuesday.
        let mut cal = Calendar::new(moment(12, 0, 0));
        assert!(cal.showing_today());
        let grid = cal.grid();
        assert_eq!(grid.len(), 42);
        assert_eq!((grid[0].day, grid[0].in_month), (29, false), "November fills the first cells");
        assert_eq!((grid[2].day, grid[2].in_month), (1, true));
        assert!(grid[17].is_today && grid[17].day == 16, "today highlighted");
        assert_eq!(grid.iter().filter(|c| c.in_month).count(), 31);
        assert_eq!(grid.iter().filter(|c| c.is_today).count(), 1);
        cal.step_month(1);
        assert_eq!((cal.shown_year, cal.shown_month), (2027, 1), "the year rolls over");
        assert!(!cal.showing_today());
        assert_eq!(cal.grid().iter().filter(|c| c.is_today).count(), 0);
        cal.step_month(-13);
        assert_eq!((cal.shown_year, cal.shown_month), (2025, 12));
        cal.go_today();
        assert!(cal.showing_today());
        // February in a leap year has its 29th in the grid.
        let feb = Calendar { shown_year: 2028, shown_month: 2, today: (2028, 2, 29) };
        assert_eq!(feb.grid().iter().filter(|c| c.in_month).count(), 29);
        assert!(feb.grid().iter().any(|c| c.is_today && c.day == 29));
    }

    #[test]
    fn meter_ring_wraps_and_reads_oldest_first() {
        let mut meter = Meter::default();
        assert_eq!(meter.latest(), (0, 0));
        assert!(meter.history().is_empty());
        meter.push(10.4, 50.0);
        meter.push(20.0, 60.0);
        assert_eq!(meter.latest(), (20, 60));
        assert_eq!(meter.history(), vec![(10, 50), (20, 60)]);
        // Past the ring's size the oldest fall off, in order; wild figures clamp.
        for i in 0..HISTORY {
            meter.push(i as f32, 200.0);
        }
        let history = meter.history();
        assert_eq!(history.len(), HISTORY);
        assert_eq!(history[0], (0, 100));
        assert_eq!(history[HISTORY - 1], ((HISTORY - 1) as u8, 100));
        assert_eq!(meter.latest(), ((HISTORY - 1) as u8, 100));
        meter.push(-5.0, 33.0);
        assert_eq!(meter.latest(), (0, 33));
        assert!(meter.cpu_average() > 0.0);
        // The needle: empty at -120 degrees, full at +120, middle at twelve.
        assert!((needle_turns(0.0) + 120.0 / 360.0).abs() < 1e-6);
        assert!((needle_turns(50.0)).abs() < 1e-6);
        assert!((needle_turns(100.0) - 120.0 / 360.0).abs() < 1e-6);
        assert_eq!(needle_turns(250.0), needle_turns(100.0));
    }

    #[test]
    fn slideshow_advances_fades_and_wraps() {
        let mut show = Slideshow::new(3, 10_000);
        assert_eq!(show.fade(), 0.0);
        show.advance(9_200);
        assert_eq!(show.index, 0);
        assert_eq!(show.fade(), 0.0, "the fade has not begun");
        show.advance(400);
        assert!((show.fade() - 0.5).abs() < 1e-6, "halfway through the crossfade");
        assert_eq!(show.next_index(), Some(1));
        show.advance(400);
        assert_eq!((show.index, show.elapsed_ms), (1, 0));
        // Sleeping through whole intervals lands on the right photo.
        show.advance(25_000);
        assert_eq!((show.index, show.elapsed_ms), (0, 5_000));
        show.step(-1);
        assert_eq!(show.index, 2);
        show.set_count(1);
        assert_eq!(show.index, 0);
        assert_eq!(show.next_index(), None);
        assert_eq!(show.fade(), 0.0, "one photo never fades into itself");
        show.set_count(0);
        show.advance(60_000);
        assert_eq!(show.index, 0);
    }

    #[test]
    fn sidebar_layout_stacks_and_seven_is_free() {
        let work = Rect::new(0, 0, 1920, 1040);
        let mut vista = Gadgets::fresh(GadgetEra::Vista, work);
        assert_eq!(vista.sidebar_rect(GadgetEra::Vista, work), Some(Rect::new(1920 - SIDEBAR_W, 0, SIDEBAR_W, 1040)));
        assert_eq!(vista.sidebar_rect(GadgetEra::Seven, work), None);
        let placed = vista.layout(GadgetEra::Vista, work);
        assert_eq!(placed.len(), 3, "clock, calendar and meter by default");
        assert_eq!(placed[0].1, Rect::new(1920 - (SIDEBAR_W + GADGET_W) / 2, SIDEBAR_GAP, GADGET_W, 140));
        assert!(placed[1].1.y > placed[0].1.bottom(), "stacked, not overlapping");
        assert!(placed.iter().all(|(_, r)| r.right() <= work.right()));
        // Hiding the column hides the docked gadgets with it.
        vista.sidebar_visible = false;
        assert!(vista.layout(GadgetEra::Vista, work).is_empty());
        assert_eq!(vista.sidebar_rect(GadgetEra::Vista, work), None);
        // Off means off.
        vista.sidebar_visible = true;
        vista.enabled = false;
        assert!(vista.layout(GadgetEra::Vista, work).is_empty());

        let mut seven = Gadgets::fresh(GadgetEra::Seven, work);
        let placed = seven.layout(GadgetEra::Seven, work);
        assert_eq!(placed.len(), 3);
        assert!(seven.gadgets.iter().all(|g| !g.in_sidebar));
        // A free gadget dragged off-screen is clamped back to a grabbable strip.
        seven.drag_to(GadgetEra::Seven, work, GadgetKind::Clock, -5000, 5000);
        let placed = seven.layout(GadgetEra::Seven, work);
        let clock = placed.iter().find(|(k, _)| *k == GadgetKind::Clock).unwrap().1;
        assert_eq!(clock.x, -GADGET_W + 32);
        assert_eq!(clock.y, work.bottom() - 24);
    }

    #[test]
    fn vista_drag_undocks_and_redocks() {
        let work = Rect::new(0, 0, 1920, 1040);
        let mut vista = Gadgets::fresh(GadgetEra::Vista, work);
        vista.layout(GadgetEra::Vista, work);
        // Dragged to the middle of the desktop: it leaves the column.
        assert!(!vista.drag_to(GadgetEra::Vista, work, GadgetKind::Clock, 800, 300));
        assert!(!vista.get(GadgetKind::Clock).unwrap().in_sidebar);
        let placed = vista.layout(GadgetEra::Vista, work);
        assert_eq!(placed.iter().find(|(k, _)| *k == GadgetKind::Clock).unwrap().1.x, 800);
        assert_eq!(placed.len(), 3);
        // Dragged back to the right edge: docked again, at the stack's end.
        assert!(vista.drag_to(GadgetEra::Vista, work, GadgetKind::Clock, 1920 - GADGET_W - 4, 500));
        assert!(vista.get(GadgetKind::Clock).unwrap().in_sidebar);
        assert_eq!(vista.gadgets.last().unwrap().kind, GadgetKind::Clock);
        let placed = vista.layout(GadgetEra::Vista, work);
        let clock = placed.iter().find(|(k, _)| *k == GadgetKind::Clock).unwrap().1;
        let meter = placed.iter().find(|(k, _)| *k == GadgetKind::CpuMeter).unwrap().1;
        assert!(clock.y > meter.bottom(), "rejoined below the others");
        // A hidden column cannot take gadgets back.
        vista.drag_to(GadgetEra::Vista, work, GadgetKind::Clock, 800, 300);
        vista.sidebar_visible = false;
        assert!(!vista.drag_to(GadgetEra::Vista, work, GadgetKind::Clock, 1920 - GADGET_W, 10));
    }

    #[test]
    fn raise_and_visibility() {
        let work = Rect::new(0, 0, 1920, 1040);
        let mut seven = Gadgets::fresh(GadgetEra::Seven, work);
        seven.raise(GadgetKind::Clock);
        assert_eq!(seven.gadgets.last().unwrap().kind, GadgetKind::Clock);
        seven.set_visible(GadgetKind::Clock, false);
        assert_eq!(seven.layout(GadgetEra::Seven, work).len(), 2);
        seven.set_visible(GadgetKind::Slideshow, true);
        assert_eq!(seven.layout(GadgetEra::Seven, work).len(), 3);
    }

    #[test]
    fn state_file_round_trips_and_forgives() {
        let work = Rect::new(0, 0, 1920, 1040);
        let mut gadgets = Gadgets::fresh(GadgetEra::Seven, work);
        gadgets.layout(GadgetEra::Seven, work);
        gadgets.drag_to(GadgetEra::Seven, work, GadgetKind::Notes, 120, 240);
        gadgets.set_visible(GadgetKind::Notes, true);
        gadgets.get_mut(GadgetKind::Notes).unwrap().note = "buy milk\nand \\ eggs".to_string();
        gadgets.get_mut(GadgetKind::Clock).unwrap().always_on_top = true;
        gadgets.get_mut(GadgetKind::Clock).unwrap().show_seconds = false;
        gadgets.get_mut(GadgetKind::Slideshow).unwrap().slide_seconds = 25;
        let text = gadgets.serialize();
        let (back, skipped) = Gadgets::parse(&text);
        assert_eq!(skipped, 0);
        assert_eq!(back, gadgets);
        // Damage: junk lines, a duplicate, a bad number, a missing gadget.
        let damaged = "\u{feff}# Bevel gadgets\r\nenabled yes\r\nwhat is this\r\ngadget clock x=abc y=50 visible=yes docked=no top=yes seconds=no slide=10\r\ngadget clock x=1 y=1\r\n";
        let (back, skipped) = Gadgets::parse(damaged);
        assert_eq!(skipped, 2);
        let clock = back.get(GadgetKind::Clock).unwrap();
        assert_eq!((clock.x, clock.y), (0, 50), "the bad field fell back, the rest held");
        assert!(clock.always_on_top && !clock.show_seconds);
        assert!(!back.get(GadgetKind::Notes).unwrap().visible, "unmentioned gadgets arrive hidden");
        assert_eq!(back.gadgets.len(), 5);
        // An empty file is a valid, quiet set.
        let (back, skipped) = Gadgets::parse("");
        assert_eq!((back.gadgets.len(), skipped), (5, 0));
        assert!(back.enabled);
    }

    #[test]
    fn hit_testing_follows_what_is_drawn() {
        let r = Rect::new(100, 100, GADGET_W, 152);
        assert_eq!(hit(GadgetKind::Calendar, r, 50, 50, true), GadgetHit::Outside);
        assert_eq!(hit(GadgetKind::Calendar, r, 114, 114, false), GadgetHit::StepMonth(-1));
        let (prev, next) = chevron_rects(r);
        assert_eq!(hit(GadgetKind::Calendar, r, next.x + 5, next.y + 5, false), GadgetHit::StepMonth(1));
        assert_eq!(hit(GadgetKind::Calendar, r, prev.x + 5, prev.y + 5, false), GadgetHit::StepMonth(-1));
        assert_eq!(hit(GadgetKind::Calendar, r, 170, 200, false), GadgetHit::Drag);
        let close = close_rect(r);
        assert_eq!(hit(GadgetKind::Clock, r, close.x + 3, close.y + 3, true), GadgetHit::Close);
        assert_eq!(hit(GadgetKind::Clock, r, close.x + 3, close.y + 3, false), GadgetHit::Drag, "no hover, no button");
        assert_eq!(hit(GadgetKind::Slideshow, r, 170, 150, false), GadgetHit::NextPhoto);
    }

    #[test]
    fn every_gadget_paints_and_the_glass_is_see_through() {
        let cal = Calendar::new(moment(10, 10, 30));
        let mut meter = Meter::default();
        for i in 0..30 {
            meter.push(i as f32 * 3.0, 55.0);
        }
        let show = Slideshow::new(0, 10_000);
        let view = GadgetView { now: moment(10, 10, 30), calendar: &cal, meter: &meter, photo: None, photo_next: None, slideshow: &show, hover: true, background: None };
        for kind in GadgetKind::ALL {
            let (w, h) = kind.size();
            let mut gadget = Gadget::new(kind, 0, 0, false);
            gadget.note = "a note that wraps over more than one line of the pad".to_string();
            let paint = |back: u32| {
                let mut fb = Framebuffer::new(w, h, back);
                paint_gadget(&mut fb, GadgetEra::Seven, &gadget, Rect::new(0, 0, w, h), &view);
                fb
            };
            let black = paint(0xFF00_0000);
            let white = paint(0xFFFF_FFFF);
            let coverage = crate::fb::coverage(&black, &white);
            // The corners are see-through (rounded), the middle is painted.
            assert_eq!(coverage[0], 0, "{kind:?} corner");
            assert!(coverage[(h / 2 * w + w / 2) as usize] >= 140, "{kind:?} middle is painted (glass is translucent)");
            // Something was actually drawn: not one flat colour.
            assert!(black.pixels.iter().any(|&p| p != black.pixels[(h / 2 * w + w / 2) as usize]));
        }
        // The Sidebar sheet is translucent all over: coverage strictly between.
        let paint = |back: u32| {
            let mut fb = Framebuffer::new(SIDEBAR_W, 200, back);
            paint_sidebar(&mut fb, Rect::new(0, 0, SIDEBAR_W, 200));
            fb
        };
        let coverage = crate::fb::coverage(&paint(0xFF00_0000), &paint(0xFFFF_FFFF));
        let mid = coverage[(100 * SIDEBAR_W + SIDEBAR_W / 2) as usize];
        assert!(mid > 40 && mid < 220, "sidebar coverage {mid}");
    }

    #[test]
    fn asset_pack_names_are_stable() {
        // The extractor's manifest and the host agree on these stems; changing
        // one silently un-skins a person's pack, so they are pinned here.
        assert_eq!(asset_name(GadgetKind::Clock), "gadgets/clock");
        assert_eq!(asset_name(GadgetKind::CpuMeter), "gadgets/cpu");
        assert_eq!(asset_name(GadgetKind::Slideshow), "gadgets/slideshow");
        assert_eq!(sidebar_asset_name(), "gadgets/sidebar");
        assert_eq!(sound_name(GadgetSound::Close), "gadgets/close");
        assert_eq!(sound_name(GadgetSound::Add), "gadgets/add");
        // Pack artwork paints (and the code fallback is what an absent pack gets).
        let cal = Calendar::new(moment(10, 10, 30));
        let meter = Meter::default();
        let show = Slideshow::new(0, 10_000);
        let face = Icon { width: 4, height: 4, pixels: vec![0xFF20_4060; 16] };
        let view = GadgetView {
            now: moment(10, 10, 30),
            calendar: &cal,
            meter: &meter,
            photo: None,
            photo_next: None,
            slideshow: &show,
            hover: false,
            background: Some(&face),
        };
        let (w, h) = GadgetKind::Clock.size();
        let gadget = Gadget::new(GadgetKind::Clock, 0, 0, false);
        let mut fb = Framebuffer::new(w, h, 0xFF00_0000);
        paint_gadget(&mut fb, GadgetEra::Vista, &gadget, Rect::new(0, 0, w, h), &view);
        assert_eq!(fb.get(2, 2), 0xFF20_4060, "the pack's face, not the drawn disc");
    }

    #[test]
    fn slideshow_paints_a_photo_and_fades_to_the_next() {
        let cal = Calendar::new(moment(10, 0, 0));
        let meter = Meter::default();
        let red = Icon { width: 4, height: 4, pixels: vec![0xFFC0_2020; 16] };
        let blue = Icon { width: 4, height: 4, pixels: vec![0xFF20_20C0; 16] };
        let mut show = Slideshow::new(2, 10_000);
        show.advance(9_600); // halfway through the fade
        let view = GadgetView {
            now: moment(10, 0, 0),
            calendar: &cal,
            meter: &meter,
            photo: Some(&red),
            photo_next: Some(&blue),
            slideshow: &show,
            hover: false,
            background: None,
        };
        let (w, h) = GadgetKind::Slideshow.size();
        let gadget = Gadget::new(GadgetKind::Slideshow, 0, 0, false);
        let mut fb = Framebuffer::new(w, h, 0xFF00_0000);
        paint_gadget(&mut fb, GadgetEra::Vista, &gadget, Rect::new(0, 0, w, h), &view);
        let mid = fb.get(w / 2, h / 2 - 6);
        let (r, b) = ((mid >> 16) & 0xFF, mid & 0xFF);
        assert!(r > 60 && b > 60, "half red, half blue: {mid:08x}");
    }
}
