//! Classic screen savers, recreated from scratch as deterministic animations painted into
//! the core framebuffer (Bevel Frutivia). No Microsoft code or artwork is used: every
//! picture below is drawn by this module's own arithmetic — the flying windows are plain
//! little window frames with no logo, the maze is our own raycaster over a maze generated
//! from the seed, and so on. The names are the descriptive names people know the savers
//! by; the recreations only aim at the same idea, not at pixel equality with any original.
//!
//! The core owns the catalogue, the settings and the animation. An animation is a pure
//! function of `(seed, config, the steps taken)`: there is no clock in here, the host
//! feeds `step(dt)` from its own timer and asks for `paint` whenever it wants a frame.
//! Coordinates are kept in unit space, so the same state paints a full screen or the
//! little preview monitor in Display Properties unchanged.
//!
//! # How the host (Windows or Linux) is meant to run this — not built yet
//!
//! - One borderless, always-on-top window of its own per monitor, covering the whole
//!   monitor, showing this module's framebuffer scaled to fit. It never touches, moves
//!   or replaces any system `.scr` file, and it does not write the system's screen-saver
//!   registry values behind the person's back.
//! - The preview in Display Properties / Screen Saver is the same `Saver` painted into
//!   the preview rectangle, stepped by the dialog's timer; choosing a saver there only
//!   changes Bevel's own setting.
//! - Any key press or real mouse movement ends the saver (the host decides the mouse
//!   threshold). A password or lock on return is the operating system's business only:
//!   the host asks Windows to lock (`LockWorkStation`) or relies on the system's own
//!   "on resume, display logon screen" policy. This module never asks for, checks or
//!   stores a password.
//! - Registering Bevel as the user's screen saver (so Windows itself starts it after the
//!   idle timeout) is optional and **off by default**; if offered at all, it is an
//!   explicit opt-in that points the user's own `SCRNSAVE.EXE` value at Bevel's program
//!   and can be undone from the same place. The idle timer itself stays the system's.
//! - The host picks the seed (from its clock or entropy) when a saver starts, so two
//!   runs differ; tests and previews pass a fixed seed and get identical frames.
//! - Photos is fed by the host: it decodes the person's pictures (the core never reads
//!   files) and hands the frames to `Saver::set_photos`; the core only sequences them,
//!   cross-fades and slowly zooms.

use crate::fb::{Framebuffer, Rect};
use crate::theme::{rgb, BarStyle, Era, Theme};

/// The longest step one `step` call will take, in seconds. A host that was asleep (or a
/// debugger pause) must not make the animation leap; longer gaps are simply dropped.
pub const MAX_DT: f32 = 0.25;

/// Which Windows generation a saver belongs to. The core's own `Era` only names the three
/// classic looks; savers span up to Windows 7, so the catalogue carries its own list and
/// `SaverEra::from_look` maps a Bevel look onto it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SaverEra {
    Win95,
    Win98,
    Win2000,
    WinXp,
    WinVista,
    Win7,
}

impl SaverEra {
    pub const ALL: [SaverEra; 6] =
        [SaverEra::Win95, SaverEra::Win98, SaverEra::Win2000, SaverEra::WinXp, SaverEra::WinVista, SaverEra::Win7];

    pub const fn title(self) -> &'static str {
        match self {
            SaverEra::Win95 => "Windows 95",
            SaverEra::Win98 => "Windows 98",
            SaverEra::Win2000 => "Windows 2000",
            SaverEra::WinXp => "Windows XP",
            SaverEra::WinVista => "Windows Vista",
            SaverEra::Win7 => "Windows 7",
        }
    }

    /// The generation a Bevel look corresponds to (the later bar styles run over the 2000
    /// look, so the style is what tells XP, Vista and 7 apart; 3.1 borrows 95's savers).
    pub const fn from_look(era: Era, style: BarStyle) -> SaverEra {
        match style {
            BarStyle::Xp => SaverEra::WinXp,
            BarStyle::Vista => SaverEra::WinVista,
            BarStyle::Seven => SaverEra::Win7,
            BarStyle::Classic | BarStyle::Win31 => match era {
                Era::Win95 => SaverEra::Win95,
                Era::Win98 => SaverEra::Win98,
                Era::Win2000 => SaverEra::Win2000,
            },
        }
    }
}

/// One saver in the catalogue. The slug is its name in settings files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SaverId {
    Starfield,
    FlyingWindows,
    Maze,
    Mystify,
    Beziers,
    Pipes,
    Text3d,
    Ribbons,
    Aurora,
    Bubbles,
    Photos,
}

impl SaverId {
    pub const ALL: [SaverId; 11] = [
        SaverId::Starfield,
        SaverId::FlyingWindows,
        SaverId::Maze,
        SaverId::Mystify,
        SaverId::Beziers,
        SaverId::Pipes,
        SaverId::Text3d,
        SaverId::Ribbons,
        SaverId::Aurora,
        SaverId::Bubbles,
        SaverId::Photos,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            SaverId::Starfield => "starfield",
            SaverId::FlyingWindows => "flying-windows",
            SaverId::Maze => "3d-maze",
            SaverId::Mystify => "mystify",
            SaverId::Beziers => "beziers",
            SaverId::Pipes => "3d-pipes",
            SaverId::Text3d => "3d-text",
            SaverId::Ribbons => "ribbons",
            SaverId::Aurora => "aurora",
            SaverId::Bubbles => "bubbles",
            SaverId::Photos => "photos",
        }
    }

    pub fn from_slug(slug: &str) -> Option<SaverId> {
        SaverId::ALL.into_iter().find(|id| id.slug().eq_ignore_ascii_case(slug.trim()))
    }
}

/// A setting a saver's Settings dialog can offer. `speed` and `density` are 1..=10.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingKind {
    Speed,
    Density,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingSpec {
    pub kind: SettingKind,
    pub label: &'static str,
}

const SPEED: SettingSpec = SettingSpec { kind: SettingKind::Speed, label: "Speed" };
const DENSITY: SettingSpec = SettingSpec { kind: SettingKind::Density, label: "Density" };
const TEXT: SettingSpec = SettingSpec { kind: SettingKind::Text, label: "Text" };
const SPEED_DENSITY: &[SettingSpec] = &[SPEED, DENSITY];
const SPEED_ONLY: &[SettingSpec] = &[SPEED];
const SPEED_TEXT: &[SettingSpec] = &[SPEED, TEXT];

/// One catalogue entry: what the saver is called, which generations shipped the idea,
/// a one-line description for the picker, and the settings it understands.
#[derive(Clone, Copy, Debug)]
pub struct SaverInfo {
    pub id: SaverId,
    pub name: &'static str,
    pub eras: &'static [SaverEra],
    pub description: &'static str,
    pub settings: &'static [SettingSpec],
}

use SaverEra::{Win2000, Win7, Win95, Win98, WinVista, WinXp};

const CATALOG: &[SaverInfo] = &[
    SaverInfo {
        id: SaverId::Starfield,
        name: "Starfield Simulation",
        eras: &[Win95, Win98],
        description: "Stars stream past as if flying through space.",
        settings: SPEED_DENSITY,
    },
    SaverInfo {
        id: SaverId::FlyingWindows,
        name: "Flying Windows",
        eras: &[Win95, Win98],
        description: "Little windows drift toward you and past.",
        settings: SPEED_DENSITY,
    },
    SaverInfo {
        id: SaverId::Maze,
        name: "3D Maze",
        eras: &[Win95, Win98],
        description: "A first-person walk through a brick maze.",
        settings: SPEED_ONLY,
    },
    SaverInfo {
        id: SaverId::Mystify,
        name: "Mystify",
        eras: &[Win95, Win98, Win2000, WinXp, WinVista, Win7],
        description: "Glowing polygons bounce and leave fading trails.",
        settings: SPEED_DENSITY,
    },
    SaverInfo {
        id: SaverId::Beziers,
        name: "Beziers",
        eras: &[Win98, Win2000],
        description: "Smooth curves sweep around, trailing behind themselves.",
        settings: SPEED_DENSITY,
    },
    SaverInfo {
        id: SaverId::Pipes,
        name: "3D Pipes",
        eras: &[Win95, Win98, Win2000, WinXp],
        description: "Pipes grow joint by joint across an invisible frame.",
        settings: SPEED_DENSITY,
    },
    SaverInfo {
        id: SaverId::Text3d,
        name: "3D Text",
        eras: &[Win2000, WinXp],
        description: "Your text, extruded and turning slowly.",
        settings: SPEED_TEXT,
    },
    SaverInfo {
        id: SaverId::Ribbons,
        name: "Ribbons",
        eras: &[WinVista, Win7],
        description: "Silky ribbons of colour wander over a dark screen.",
        settings: SPEED_DENSITY,
    },
    SaverInfo {
        id: SaverId::Aurora,
        name: "Aurora",
        eras: &[WinVista],
        description: "Northern-lights curtains ripple over a starry sky.",
        settings: SPEED_ONLY,
    },
    SaverInfo {
        id: SaverId::Bubbles,
        name: "Bubbles",
        eras: &[WinVista, Win7],
        description: "Soap bubbles float up over a soft blue wash.",
        settings: SPEED_DENSITY,
    },
    SaverInfo {
        id: SaverId::Photos,
        name: "Photos",
        eras: &[WinVista, Win7],
        description: "A slow slideshow of pictures the host supplies.",
        settings: SPEED_ONLY,
    },
];

/// Every saver, in catalogue order (roughly the order the generations introduced them).
pub fn catalog() -> &'static [SaverInfo] {
    CATALOG
}

pub fn info(id: SaverId) -> &'static SaverInfo {
    CATALOG.iter().find(|entry| entry.id == id).expect("every SaverId is in the catalogue")
}

/// The savers a generation offered, in catalogue order, each at most once.
pub fn for_era(era: SaverEra) -> Vec<&'static SaverInfo> {
    CATALOG.iter().filter(|entry| entry.eras.contains(&era)).collect()
}

pub fn available_in(id: SaverId, era: SaverEra) -> bool {
    info(id).eras.contains(&era)
}

/// A saver's settings. `speed` and `density` are 1..=10 (5 is the classic pace);
/// `text` is only read by 3D Text. For Photos, `speed` sets the pace of the show:
/// each picture stays about `12 - speed` seconds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub speed: u8,
    pub density: u8,
    pub text: String,
}

/// The settings a saver starts with before the person changes anything.
pub fn default_config(id: SaverId) -> Config {
    let (speed, density, text) = match id {
        SaverId::Starfield => (5, 6, ""),
        SaverId::FlyingWindows => (4, 5, ""),
        SaverId::Maze => (5, 5, ""),
        SaverId::Mystify => (5, 5, ""),
        SaverId::Beziers => (5, 5, ""),
        SaverId::Pipes => (5, 5, ""),
        SaverId::Text3d => (5, 5, "Frutivia"),
        SaverId::Ribbons => (5, 5, ""),
        SaverId::Aurora => (5, 5, ""),
        SaverId::Bubbles => (5, 5, ""),
        SaverId::Photos => (5, 5, ""),
    };
    Config { speed, density, text: text.to_string() }
}

impl Config {
    /// Clamp the numbers into 1..=10 and tidy the text (one line, at most 64 chars).
    pub fn sanitized(mut self) -> Config {
        self.speed = self.speed.clamp(1, 10);
        self.density = self.density.clamp(1, 10);
        self.text = self.text.chars().filter(|c| !c.is_control()).take(64).collect::<String>().trim().to_string();
        self
    }

    /// How fast the animation runs against its classic pace (speed 5 is 1.0).
    pub fn speed_factor(&self) -> f32 {
        f32::from(self.speed.clamp(1, 10)) / 5.0
    }

    /// `name = value` lines, as the rest of Bevel's settings files are written.
    pub fn to_text(&self) -> String {
        format!("speed = {}\ndensity = {}\ntext = {}\n", self.speed, self.density, self.text)
    }

    /// Read settings over the saver's defaults. Unknown lines and unreadable numbers
    /// are ignored, so a hand-edited file can never break the saver.
    pub fn parse(id: SaverId, text: &str) -> Config {
        let mut config = default_config(id);
        for line in text.lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            match name.trim().to_ascii_lowercase().as_str() {
                "speed" => {
                    if let Ok(n) = value.trim().parse::<i32>() {
                        config.speed = n.clamp(1, 10) as u8;
                    }
                }
                "density" => {
                    if let Ok(n) = value.trim().parse::<i32>() {
                        config.density = n.clamp(1, 10) as u8;
                    }
                }
                "text" => config.text = value.trim().to_string(),
                _ => {}
            }
        }
        config.sanitized()
    }
}

/// A tiny deterministic generator (xorshift64*). The same seed always walks the same
/// sequence, on every platform, which is what makes the animations testable.
#[derive(Clone, Debug)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A float in [0, 1).
    fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A float in [lo, hi).
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.unit() * (hi - lo)
    }

    /// An integer in [0, n). `n` must be positive.
    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

// ---- colour and drawing helpers (all clipped by the framebuffer itself) ----

/// HSV to an opaque framebuffer pixel. Hue in degrees, saturation/value in 0..=1.
fn hsv(hue: f32, sat: f32, val: f32) -> u32 {
    let h = hue.rem_euclid(360.0) / 60.0;
    let c = val * sat;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let m = val - c;
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let chan = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    0xFF00_0000 | (chan(r) << 16) | (chan(g) << 8) | chan(b)
}

/// `a` moved `t` of the way toward `b` (t in 0..=1), per channel.
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let chan = |shift: u32| {
        let (ca, cb) = (((a >> shift) & 0xFF) as f32, ((b >> shift) & 0xFF) as f32);
        (ca + (cb - ca) * t).round().clamp(0.0, 255.0) as u32
    };
    0xFF00_0000 | (chan(16) << 16) | (chan(8) << 8) | chan(0)
}

/// Lay `color` over one pixel with coverage `alpha` in 0..=1.
fn blend_pixel(fb: &mut Framebuffer, x: i32, y: i32, color: u32, alpha: f32) {
    if x < 0 || y < 0 || x >= fb.width || y >= fb.height || alpha <= 0.0 {
        return;
    }
    if alpha >= 1.0 {
        fb.set(x, y, color);
        return;
    }
    let under = fb.get(x, y);
    fb.set(x, y, mix(under, color, alpha));
}

/// A filled disc of radius `r` (0 is a single pixel), blended by `alpha`.
fn disc(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, color: u32, alpha: f32) {
    if r <= 0 {
        blend_pixel(fb, cx, cy, color, alpha);
        return;
    }
    for y in cy - r..=cy + r {
        for x in cx - r..=cx + r {
            let (dx, dy) = (x - cx, y - cy);
            if dx * dx + dy * dy <= r * r {
                blend_pixel(fb, x, y, color, alpha);
            }
        }
    }
}

/// A straight line (Bresenham), stamped with a disc of radius `r`.
fn line(fb: &mut Framebuffer, from: (i32, i32), to: (i32, i32), r: i32, color: u32, alpha: f32) {
    let (mut x, mut y) = from;
    let (dx, dy) = ((to.0 - from.0).abs(), -(to.1 - from.1).abs());
    let (sx, sy) = (if from.0 < to.0 { 1 } else { -1 }, if from.1 < to.1 { 1 } else { -1 });
    let mut err = dx + dy;
    loop {
        disc(fb, x, y, r, color, alpha);
        if (x, y) == to {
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

/// Fill the whole canvas with a vertical gradient.
fn gradient(fb: &mut Framebuffer, top: u32, bottom: u32) {
    if fb.width <= 0 || fb.height <= 0 {
        return;
    }
    for y in 0..fb.height {
        let t = if fb.height > 1 { y as f32 / (fb.height - 1) as f32 } else { 0.0 };
        fb.hline(0, y, fb.width, mix(top, bottom, t));
    }
}

/// A unit-space point (0..=1 across, 0..=1 down) as a canvas pixel.
fn at(fb: &Framebuffer, x: f32, y: f32) -> (i32, i32) {
    ((x * fb.width as f32) as i32, (y * fb.height as f32) as i32)
}

// ---- the running saver ----

/// A running screen saver: its state, advanced only by `step`, painted by `paint`.
pub struct Saver {
    id: SaverId,
    config: Config,
    rng: Rng,
    /// Real seconds stepped (after the `MAX_DT` clamp), whatever the speed setting.
    elapsed: f32,
    /// Animation seconds: `elapsed` scaled by the speed setting. Painters that are a
    /// function of time (Aurora's curtains, hue cycles) read this.
    anim: f32,
    frames: u64,
    inner: Inner,
}

enum Inner {
    Starfield(Starfield),
    FlyingWindows(FlyingWindows),
    Maze(Maze),
    Mystify(Mystify),
    Beziers(Beziers),
    Pipes(Pipes),
    Text3d(Text3d),
    Ribbons(Ribbons),
    Aurora(Aurora),
    Bubbles(Bubbles),
    Photos(Photos),
}

impl Saver {
    /// Start a saver. The same `(id, seed, config)` always starts the same animation.
    pub fn new(id: SaverId, seed: u64, config: Config) -> Saver {
        let config = config.sanitized();
        let mut rng = Rng::new(seed);
        let inner = match id {
            SaverId::Starfield => Inner::Starfield(Starfield::new(&mut rng, &config)),
            SaverId::FlyingWindows => Inner::FlyingWindows(FlyingWindows::new(&mut rng, &config)),
            SaverId::Maze => Inner::Maze(Maze::new(&mut rng)),
            SaverId::Mystify => Inner::Mystify(Mystify::new(&mut rng, &config)),
            SaverId::Beziers => Inner::Beziers(Beziers::new(&mut rng, &config)),
            SaverId::Pipes => Inner::Pipes(Pipes::new(&mut rng, &config)),
            SaverId::Text3d => Inner::Text3d(Text3d::new(&mut rng)),
            SaverId::Ribbons => Inner::Ribbons(Ribbons::new(&mut rng, &config)),
            SaverId::Aurora => Inner::Aurora(Aurora::new(&mut rng)),
            SaverId::Bubbles => Inner::Bubbles(Bubbles::new(&mut rng, &config)),
            SaverId::Photos => Inner::Photos(Photos::new()),
        };
        Saver { id, config, rng, elapsed: 0.0, anim: 0.0, frames: 0, inner }
    }

    pub fn id(&self) -> SaverId {
        self.id
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn elapsed(&self) -> f32 {
        self.elapsed
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Hand the Photos saver its pictures (decoded by the host). Returns false for any
    /// other saver. An empty list brings back the placeholder painting.
    pub fn set_photos(&mut self, photos: Vec<Framebuffer>) -> bool {
        match &mut self.inner {
            Inner::Photos(state) => {
                state.photos = photos.into_iter().filter(|p| p.width > 0 && p.height > 0).collect();
                state.index = 0;
                state.in_slide = 0.0;
                true
            }
            _ => false,
        }
    }

    /// Advance by `dt` seconds of host time. Negative, NaN and over-long steps are
    /// tamed (see `MAX_DT`), never trusted.
    pub fn step(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(MAX_DT);
        self.elapsed += dt;
        self.frames += 1;
        let anim_dt = dt * self.config.speed_factor();
        self.anim += anim_dt;
        let (rng, config) = (&mut self.rng, &self.config);
        match &mut self.inner {
            Inner::Starfield(s) => s.step(anim_dt, rng),
            Inner::FlyingWindows(s) => s.step(anim_dt, rng),
            Inner::Maze(s) => s.step(anim_dt, rng),
            Inner::Mystify(s) => s.step(anim_dt),
            Inner::Beziers(s) => s.step(anim_dt),
            Inner::Pipes(s) => s.step(anim_dt, rng),
            Inner::Text3d(s) => s.step(anim_dt),
            Inner::Ribbons(s) => s.step(anim_dt, self.anim),
            Inner::Aurora(_) => {} // a pure function of `anim`; nothing to advance
            Inner::Bubbles(s) => s.step(anim_dt, rng),
            Inner::Photos(s) => s.step(dt, config), // the show's pace is its own setting
        }
    }

    /// Paint the current frame over the whole canvas. `theme`, when the host has one,
    /// lends its window colours to Flying Windows; everything else paints in its own
    /// colours, as the originals did. Safe on any canvas size, including 0×0.
    pub fn paint(&self, fb: &mut Framebuffer, theme: Option<&Theme>) {
        if fb.width <= 0 || fb.height <= 0 {
            return;
        }
        match &self.inner {
            Inner::Starfield(s) => s.paint(fb),
            Inner::FlyingWindows(s) => s.paint(fb, theme),
            Inner::Maze(s) => s.paint(fb),
            Inner::Mystify(s) => s.paint(fb, self.anim),
            Inner::Beziers(s) => s.paint(fb, self.anim),
            Inner::Pipes(s) => s.paint(fb),
            Inner::Text3d(s) => s.paint(fb, &self.config, self.anim),
            Inner::Ribbons(s) => s.paint(fb),
            Inner::Aurora(s) => s.paint(fb, self.anim),
            Inner::Bubbles(s) => s.paint(fb, self.anim),
            Inner::Photos(s) => s.paint(fb, &self.config),
        }
    }
}

// ---- Starfield Simulation ----

struct Star {
    /// Direction from the centre, each in -1..=1; `z` is the distance, 1 far, 0 here.
    x: f32,
    y: f32,
    z: f32,
}

struct Starfield {
    stars: Vec<Star>,
}

impl Starfield {
    fn new(rng: &mut Rng, config: &Config) -> Starfield {
        let count = 40 + usize::from(config.density) * 30;
        let stars = (0..count)
            .map(|_| Star { x: rng.range(-1.0, 1.0), y: rng.range(-1.0, 1.0), z: rng.range(0.05, 1.0) })
            .collect();
        Starfield { stars }
    }

    fn step(&mut self, dt: f32, rng: &mut Rng) {
        for star in &mut self.stars {
            star.z -= dt * 0.35;
            if star.z <= 0.04 {
                star.x = rng.range(-1.0, 1.0);
                star.y = rng.range(-1.0, 1.0);
                star.z = 1.0;
            }
        }
    }

    fn paint(&self, fb: &mut Framebuffer) {
        fb.fill(Rect::new(0, 0, fb.width, fb.height), rgb(0x000000));
        let (cx, cy) = (fb.width as f32 / 2.0, fb.height as f32 / 2.0);
        let scale = fb.width.min(fb.height) as f32 * 0.5;
        for star in &self.stars {
            let project = |z: f32| ((cx + star.x / z * scale) as i32, (cy + star.y / z * scale) as i32);
            let here = project(star.z);
            if here.0 < -8 || here.1 < -8 || here.0 > fb.width + 8 || here.1 > fb.height + 8 {
                continue;
            }
            let bright = (1.05 - star.z).clamp(0.15, 1.0);
            let color = hsv(220.0, 0.12, bright);
            // A short streak back along the flight path, longer as the star nears.
            let behind = project(star.z + 0.035);
            line(fb, behind, here, 0, color, 1.0);
            if star.z < 0.3 {
                disc(fb, here.0, here.1, 1, color, 1.0);
            }
        }
    }
}

// ---- Flying Windows ----

struct FlyingWindow {
    x: f32,
    y: f32,
    z: f32,
}

struct FlyingWindows {
    windows: Vec<FlyingWindow>,
}

impl FlyingWindows {
    fn new(rng: &mut Rng, config: &Config) -> FlyingWindows {
        let count = 4 + usize::from(config.density) * 3;
        let windows = (0..count)
            .map(|_| FlyingWindow { x: rng.range(-0.7, 0.7), y: rng.range(-0.55, 0.55), z: rng.range(0.2, 1.0) })
            .collect();
        FlyingWindows { windows }
    }

    fn step(&mut self, dt: f32, rng: &mut Rng) {
        for window in &mut self.windows {
            window.z -= dt * 0.16;
            if window.z <= 0.14 {
                window.x = rng.range(-0.7, 0.7);
                window.y = rng.range(-0.55, 0.55);
                window.z = 1.0;
            }
        }
    }

    fn paint(&self, fb: &mut Framebuffer, theme: Option<&Theme>) {
        fb.fill(Rect::new(0, 0, fb.width, fb.height), rgb(0x000000));
        let (face, highlight, shadow, dark) = match theme {
            Some(theme) => (theme.colors.face, theme.colors.highlight, theme.colors.shadow, theme.colors.dark_shadow),
            None => (rgb(0xC0C0C0), rgb(0xFFFFFF), rgb(0x808080), rgb(0x000000)),
        };
        let (cx, cy) = (fb.width as f32 / 2.0, fb.height as f32 / 2.0);
        let min_dim = fb.width.min(fb.height) as f32;
        // Far windows first, so near ones overlap them.
        let mut order: Vec<usize> = (0..self.windows.len()).collect();
        order.sort_by(|&a, &b| self.windows[b].z.total_cmp(&self.windows[a].z));
        for index in order {
            let window = &self.windows[index];
            let h = (0.055 / window.z * min_dim).max(6.0);
            let w = h * 1.45;
            let x = (cx + window.x / window.z * fb.width as f32 * 0.42 - w / 2.0) as i32;
            let y = (cy + window.y / window.z * fb.height as f32 * 0.42 - h / 2.0) as i32;
            let (w, h) = (w as i32, h as i32);
            let rect = Rect::new(x, y, w, h);
            fb.fill(rect, face);
            fb.frame(rect, highlight, dark);
            fb.frame(rect.inset(1, 1, 1, 1), face, shadow);
            // Title bar: a plain navy-to-sky gradient (no logo, no text), three buttons.
            let title_h = (h / 6).clamp(3, 18);
            let title = Rect::new(x + 3, y + 3, (w - 6).max(0), title_h);
            for col in 0..title.w {
                let t = if title.w > 1 { col as f32 / (title.w - 1) as f32 } else { 0.0 };
                fb.vline(title.x + col, title.y, title.h, mix(rgb(0x000080), rgb(0x1084D0), t));
            }
            let button = (title_h - 2).max(2);
            for i in 0..3 {
                let bx = title.right() - 2 - (i + 1) * (button + 1);
                if bx <= title.x {
                    break;
                }
                let brect = Rect::new(bx, title.y + 1, button, button);
                fb.fill(brect, face);
                fb.frame(brect, highlight, dark);
            }
            // The client area: empty white, as a window nobody has drawn in yet.
            let client = Rect::new(x + 4, y + title_h + 6, (w - 8).max(0), (h - title_h - 10).max(0));
            fb.fill(client, rgb(0xFFFFFF));
            fb.frame(client, shadow, highlight);
        }
    }
}

// ---- Mystify and Beziers: bouncing points with fading trails ----

/// Points bouncing inside the unit square, remembering where they were. Mystify joins
/// them into polygons; Beziers uses them as a curve's control points.
struct Bouncing {
    points: Vec<(f32, f32)>,
    velocities: Vec<(f32, f32)>,
    /// Past point sets, oldest first.
    trail: Vec<Vec<(f32, f32)>>,
    since_trail: f32,
}

impl Bouncing {
    fn new(rng: &mut Rng, count: usize) -> Bouncing {
        let points = (0..count).map(|_| (rng.range(0.05, 0.95), rng.range(0.05, 0.95))).collect();
        let velocities = (0..count)
            .map(|_| {
                let angle = rng.range(0.0, std::f32::consts::TAU);
                let speed = rng.range(0.10, 0.22);
                (angle.cos() * speed, angle.sin() * speed)
            })
            .collect();
        Bouncing { points, velocities, trail: Vec::new(), since_trail: 0.0 }
    }

    fn step(&mut self, dt: f32, trail_len: usize) {
        for (point, velocity) in self.points.iter_mut().zip(&mut self.velocities) {
            point.0 += velocity.0 * dt;
            point.1 += velocity.1 * dt;
            if !(0.02..=0.98).contains(&point.0) {
                velocity.0 = -velocity.0;
                point.0 = point.0.clamp(0.02, 0.98);
            }
            if !(0.02..=0.98).contains(&point.1) {
                velocity.1 = -velocity.1;
                point.1 = point.1.clamp(0.02, 0.98);
            }
        }
        self.since_trail += dt;
        if self.since_trail >= 0.035 {
            self.since_trail = 0.0;
            self.trail.push(self.points.clone());
            if self.trail.len() > trail_len {
                self.trail.remove(0);
            }
        }
    }
}

struct Mystify {
    polygons: Vec<Bouncing>,
    trail_len: usize,
}

impl Mystify {
    fn new(rng: &mut Rng, config: &Config) -> Mystify {
        // Density: more vertices and a longer trail.
        let vertices = 3 + usize::from(config.density) / 2;
        Mystify {
            polygons: vec![Bouncing::new(rng, vertices), Bouncing::new(rng, vertices)],
            trail_len: 10 + usize::from(config.density) * 3,
        }
    }

    fn step(&mut self, dt: f32) {
        for polygon in &mut self.polygons {
            polygon.step(dt, self.trail_len);
        }
    }

    fn paint(&self, fb: &mut Framebuffer, anim: f32) {
        fb.fill(Rect::new(0, 0, fb.width, fb.height), rgb(0x000000));
        for (index, polygon) in self.polygons.iter().enumerate() {
            let hue = anim * 24.0 + index as f32 * 150.0;
            let draw = |fb: &mut Framebuffer, points: &[(f32, f32)], alpha: f32, bright: f32| {
                for i in 0..points.len() {
                    let a = at(fb, points[i].0, points[i].1);
                    let b = at(fb, points[(i + 1) % points.len()].0, points[(i + 1) % points.len()].1);
                    line(fb, a, b, 0, hsv(hue + i as f32 * 18.0, 0.85, bright), alpha);
                }
            };
            let total = polygon.trail.len().max(1) as f32;
            for (age, past) in polygon.trail.iter().enumerate() {
                let fade = (age + 1) as f32 / total;
                draw(fb, past, fade * 0.55, 0.35 + fade * 0.5);
            }
            draw(fb, &polygon.points, 1.0, 1.0);
        }
    }
}

struct Beziers {
    curves: Vec<Bouncing>,
    trail_len: usize,
}

impl Beziers {
    fn new(rng: &mut Rng, config: &Config) -> Beziers {
        let count = 1 + usize::from(config.density) / 4;
        Beziers {
            curves: (0..count).map(|_| Bouncing::new(rng, 4)).collect(),
            trail_len: 8 + usize::from(config.density) * 3,
        }
    }

    fn step(&mut self, dt: f32) {
        for curve in &mut self.curves {
            curve.step(dt, self.trail_len);
        }
    }

    fn paint(&self, fb: &mut Framebuffer, anim: f32) {
        fb.fill(Rect::new(0, 0, fb.width, fb.height), rgb(0x000000));
        for (index, curve) in self.curves.iter().enumerate() {
            let hue = anim * 18.0 + index as f32 * 120.0;
            let draw = |fb: &mut Framebuffer, points: &[(f32, f32)], alpha: f32, bright: f32| {
                let mut previous = at(fb, points[0].0, points[0].1);
                for step in 1..=48 {
                    let t = step as f32 / 48.0;
                    let u = 1.0 - t;
                    let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    let x: f32 = points.iter().zip(weights).map(|(p, w)| p.0 * w).sum();
                    let y: f32 = points.iter().zip(weights).map(|(p, w)| p.1 * w).sum();
                    let here = at(fb, x, y);
                    line(fb, previous, here, 0, hsv(hue + t * 60.0, 0.8, bright), alpha);
                    previous = here;
                }
            };
            let total = curve.trail.len().max(1) as f32;
            for (age, past) in curve.trail.iter().enumerate() {
                let fade = (age + 1) as f32 / total;
                draw(fb, past, fade * 0.5, 0.3 + fade * 0.55);
            }
            draw(fb, &curve.points, 1.0, 1.0);
        }
    }
}

// ---- Ribbons ----

struct Ribbon {
    head: (f32, f32),
    heading: f32,
    phase: f32,
    hue: f32,
    /// Past head positions, oldest first.
    trail: Vec<(f32, f32)>,
}

struct Ribbons {
    ribbons: Vec<Ribbon>,
    trail_len: usize,
}

impl Ribbons {
    fn new(rng: &mut Rng, config: &Config) -> Ribbons {
        let count = 2 + usize::from(config.density) / 3;
        let ribbons = (0..count)
            .map(|i| Ribbon {
                head: (rng.range(0.2, 0.8), rng.range(0.2, 0.8)),
                heading: rng.range(0.0, std::f32::consts::TAU),
                phase: rng.range(0.0, std::f32::consts::TAU),
                hue: i as f32 * 70.0 + rng.range(0.0, 40.0),
                trail: Vec::new(),
            })
            .collect();
        Ribbons { ribbons, trail_len: 60 + usize::from(config.density) * 32 }
    }

    fn step(&mut self, dt: f32, anim: f32) {
        for ribbon in &mut self.ribbons {
            // A wandering heading, steered back toward the middle near the edges so a
            // ribbon never leaves the screen for long.
            ribbon.heading += (anim * 0.7 + ribbon.phase).sin() * dt * 1.6;
            let to_centre = (0.5 - ribbon.head.1).atan2(0.5 - ribbon.head.0);
            let edge = (ribbon.head.0 - 0.5).abs().max((ribbon.head.1 - 0.5).abs());
            if edge > 0.36 {
                let mut turn = to_centre - ribbon.heading;
                while turn > std::f32::consts::PI {
                    turn -= std::f32::consts::TAU;
                }
                while turn < -std::f32::consts::PI {
                    turn += std::f32::consts::TAU;
                }
                ribbon.heading += turn * dt * 1.8;
            }
            ribbon.head.0 = (ribbon.head.0 + ribbon.heading.cos() * dt * 0.16).clamp(0.01, 0.99);
            ribbon.head.1 = (ribbon.head.1 + ribbon.heading.sin() * dt * 0.16).clamp(0.01, 0.99);
            ribbon.trail.push(ribbon.head);
            if ribbon.trail.len() > self.trail_len {
                ribbon.trail.remove(0);
            }
        }
    }

    fn paint(&self, fb: &mut Framebuffer) {
        gradient(fb, rgb(0x050914), rgb(0x0B1026));
        let min_dim = fb.width.min(fb.height) as f32;
        for ribbon in &self.ribbons {
            let total = ribbon.trail.len().max(1) as f32;
            for (i, pair) in ribbon.trail.windows(2).enumerate() {
                let age = i as f32 / total; // 0 at the tail, 1 at the head
                let color = hsv(ribbon.hue + age * 90.0, 0.75, 0.35 + age * 0.65);
                let a = at(fb, pair[0].0, pair[0].1);
                let b = at(fb, pair[1].0, pair[1].1);
                let radius = (min_dim * 0.024 * age) as i32;
                // A wide faint pass under a narrower bright one: the silky glow.
                line(fb, a, b, radius + 3, color, 0.10 + age * 0.10);
                line(fb, a, b, radius, color, 0.35 + age * 0.65);
            }
        }
    }
}

// ---- Aurora ----

struct Aurora {
    /// (x, y, brightness) in unit space, fixed for the run.
    stars: Vec<(f32, f32, f32)>,
    phases: [f32; 3],
}

impl Aurora {
    fn new(rng: &mut Rng) -> Aurora {
        let stars = (0..160).map(|_| (rng.unit(), rng.unit() * 0.8, rng.range(0.25, 1.0))).collect();
        Aurora { stars, phases: [rng.range(0.0, 6.0), rng.range(0.0, 6.0), rng.range(0.0, 6.0)] }
    }

    fn paint(&self, fb: &mut Framebuffer, anim: f32) {
        gradient(fb, rgb(0x02060F), rgb(0x0A1A2E));
        for &(x, y, bright) in &self.stars {
            let (px, py) = at(fb, x, y);
            blend_pixel(fb, px, py, hsv(210.0, 0.15, bright), 0.9);
        }
        let (w, h) = (fb.width as f32, fb.height as f32);
        // Three curtains, back to front. Each column hangs from a rippling top edge and
        // fades downward, green at the hem through teal to violet.
        for layer in 0..3 {
            let phase = self.phases[layer];
            let depth = layer as f32;
            let mut x = 0;
            while x < fb.width {
                let u = x as f32 / w.max(1.0);
                let top = h * (0.10 + depth * 0.09)
                    + (u * 5.0 + anim * 0.35 + phase).sin() * h * 0.055
                    + (u * 11.0 - anim * 0.22 + phase * 2.0).sin() * h * 0.028;
                let curtain = h * (0.42 - depth * 0.05);
                let shimmer = 0.75 + 0.25 * (u * 23.0 + anim * 0.8 + phase).sin();
                let mut dy = 0.0;
                while dy < curtain {
                    let v = dy / curtain;
                    let alpha = (1.0 - v).powf(1.6) * 0.30 * shimmer;
                    if alpha > 0.01 {
                        let color = hsv(130.0 + v * 150.0 + depth * 18.0, 0.85, 0.55 + (1.0 - v) * 0.45);
                        for yy in 0..3 {
                            for xx in 0..2 {
                                blend_pixel(fb, x + xx, (top + dy) as i32 + yy, color, alpha);
                            }
                        }
                    }
                    dy += 3.0;
                }
                x += 2;
            }
        }
        // A dark horizon so the curtains hang over something.
        let horizon = (h * 0.86) as i32;
        for y in horizon..fb.height {
            let t = (y - horizon) as f32 / (fb.height - horizon).max(1) as f32;
            fb.hline(0, y, fb.width, mix(rgb(0x06121F), rgb(0x01040A), t));
        }
    }
}

// ---- Bubbles ----

struct Bubble {
    x: f32,
    y: f32,
    /// Radius as a share of the smaller canvas side.
    r: f32,
    rise: f32,
    phase: f32,
    hue: f32,
}

struct Bubbles {
    bubbles: Vec<Bubble>,
}

impl Bubbles {
    fn new(rng: &mut Rng, config: &Config) -> Bubbles {
        let count = 6 + usize::from(config.density) * 4;
        let bubbles = (0..count).map(|_| Bubble::spawn(rng, true)).collect();
        Bubbles { bubbles }
    }

    fn step(&mut self, dt: f32, rng: &mut Rng) {
        for bubble in &mut self.bubbles {
            bubble.y -= bubble.rise * dt;
            if bubble.y < -bubble.r * 2.0 {
                *bubble = Bubble::spawn(rng, false);
            }
        }
    }

    fn paint(&self, fb: &mut Framebuffer, anim: f32) {
        gradient(fb, rgb(0x7FB6D9), rgb(0x1D4E79));
        let min_dim = fb.width.min(fb.height) as f32;
        // Small (far) bubbles first.
        let mut order: Vec<usize> = (0..self.bubbles.len()).collect();
        order.sort_by(|&a, &b| self.bubbles[a].r.total_cmp(&self.bubbles[b].r));
        for index in order {
            let bubble = &self.bubbles[index];
            let wobble = (anim * 1.7 + bubble.phase).sin() * 0.008;
            let (cx, cy) = at(fb, bubble.x + wobble, bubble.y);
            let r = (bubble.r * min_dim).max(2.0) as i32;
            // A translucent body, a brighter rim, and one highlight: a soap bubble.
            disc(fb, cx, cy, r, hsv(bubble.hue, 0.25, 1.0), 0.16);
            for angle_step in 0..72 {
                let angle = angle_step as f32 / 72.0 * std::f32::consts::TAU;
                let (rx, ry) = (cx + (angle.cos() * r as f32) as i32, cy + (angle.sin() * r as f32) as i32);
                blend_pixel(fb, rx, ry, rgb(0xFFFFFF), 0.55);
                blend_pixel(fb, rx, ry + 1, hsv(bubble.hue, 0.4, 0.9), 0.25);
            }
            let (hx, hy) = (cx - r / 3, cy - r / 3);
            disc(fb, hx, hy, (r / 5).max(1), rgb(0xFFFFFF), 0.75);
            disc(fb, cx + r / 3, cy + r / 2, (r / 8).max(1), rgb(0xFFFFFF), 0.30);
        }
    }
}

impl Bubble {
    fn spawn(rng: &mut Rng, anywhere: bool) -> Bubble {
        Bubble {
            x: rng.range(0.03, 0.97),
            y: if anywhere { rng.range(0.0, 1.05) } else { rng.range(1.02, 1.15) },
            r: rng.range(0.018, 0.085),
            rise: rng.range(0.025, 0.075),
            phase: rng.range(0.0, std::f32::consts::TAU),
            hue: rng.range(180.0, 320.0),
        }
    }
}

// ---- 3D Maze ----

/// A generated maze, walked automatically along its solution, painted by raycasting.
/// Simplified next to the original (no rat, no start/finish signs, plain brick shading)
/// but a real first-person maze, and the walk is exact: it follows the shortest path.
struct Maze {
    /// `true` is wall. Row-major, `size`×`size`, odd size with a wall border.
    walls: Vec<bool>,
    size: i32,
    goal: (i32, i32),
    /// The solution as cell centres to walk through, start first, goal last.
    path: Vec<(f32, f32)>,
    waypoint: usize,
    pos: (f32, f32),
    angle: f32,
    mazes_walked: u64,
}

impl Maze {
    fn new(rng: &mut Rng) -> Maze {
        let mut maze = Maze {
            walls: Vec::new(),
            size: 15,
            goal: (13, 13),
            path: Vec::new(),
            waypoint: 0,
            pos: (1.5, 1.5),
            angle: 0.0,
            mazes_walked: 0,
        };
        maze.generate(rng);
        maze
    }

    /// Carve a perfect maze (recursive backtracker) and solve it (breadth-first).
    fn generate(&mut self, rng: &mut Rng) {
        let size = self.size;
        self.walls = vec![true; (size * size) as usize];
        let at = |walls: &[bool], x: i32, y: i32| walls[(y * size + x) as usize];
        let mut stack = vec![(1, 1)];
        self.walls[(size + 1) as usize] = false;
        while let Some(&(x, y)) = stack.last() {
            let mut options = Vec::new();
            for (dx, dy) in [(2, 0), (-2, 0), (0, 2), (0, -2)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx > 0 && ny > 0 && nx < size - 1 && ny < size - 1 && at(&self.walls, nx, ny) {
                    options.push((nx, ny));
                }
            }
            if options.is_empty() {
                stack.pop();
                continue;
            }
            let (nx, ny) = options[rng.below(options.len())];
            self.walls[(((y + ny) / 2) * size + (x + nx) / 2) as usize] = false;
            self.walls[(ny * size + nx) as usize] = false;
            stack.push((nx, ny));
        }
        self.goal = (size - 2, size - 2);
        self.path = self.solve();
        self.waypoint = 1.min(self.path.len().saturating_sub(1));
        self.pos = (1.5, 1.5);
        if let Some(&(gx, gy)) = self.path.get(1) {
            self.angle = (gy - 1.5).atan2(gx - 1.5);
        }
    }

    fn is_wall(&self, x: i32, y: i32) -> bool {
        x < 0 || y < 0 || x >= self.size || y >= self.size || self.walls[(y * self.size + x) as usize]
    }

    /// Breadth-first shortest path from (1, 1) to the goal, as cell centres.
    fn solve(&self) -> Vec<(f32, f32)> {
        let size = self.size;
        let mut came_from = vec![usize::MAX; (size * size) as usize];
        let start = (size + 1) as usize;
        let goal = (self.goal.1 * size + self.goal.0) as usize;
        came_from[start] = start;
        let mut queue = vec![start];
        let mut head = 0;
        while head < queue.len() {
            let cell = queue[head];
            head += 1;
            if cell == goal {
                break;
            }
            let (x, y) = ((cell as i32) % size, (cell as i32) / size);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if !self.is_wall(nx, ny) {
                    let next = (ny * size + nx) as usize;
                    if came_from[next] == usize::MAX {
                        came_from[next] = cell;
                        queue.push(next);
                    }
                }
            }
        }
        let mut cells = vec![goal];
        while *cells.last().unwrap() != start {
            cells.push(came_from[*cells.last().unwrap()]);
        }
        cells.reverse();
        cells.iter().map(|&c| ((c as i32 % size) as f32 + 0.5, (c as i32 / size) as f32 + 0.5)).collect()
    }

    fn step(&mut self, dt: f32, rng: &mut Rng) {
        if self.waypoint >= self.path.len() {
            self.mazes_walked += 1;
            self.generate(rng);
            return;
        }
        let target = self.path[self.waypoint];
        let (dx, dy) = (target.0 - self.pos.0, target.1 - self.pos.1);
        let distance = (dx * dx + dy * dy).sqrt();
        if distance < 0.08 {
            self.waypoint += 1;
            return;
        }
        // Turn toward the waypoint, walking faster the better aligned we are.
        let wanted = dy.atan2(dx);
        let mut turn = wanted - self.angle;
        while turn > std::f32::consts::PI {
            turn -= std::f32::consts::TAU;
        }
        while turn < -std::f32::consts::PI {
            turn += std::f32::consts::TAU;
        }
        self.angle += turn.clamp(-2.4 * dt, 2.4 * dt);
        let pace = 1.5 * (1.0 - (turn.abs() / std::f32::consts::PI).min(0.75));
        let step = (pace * dt).min(distance);
        self.pos.0 += self.angle.cos() * step;
        self.pos.1 += self.angle.sin() * step;
    }

    fn paint(&self, fb: &mut Framebuffer) {
        let (w, h) = (fb.width, fb.height);
        // Ceiling and floor first; the walls are drawn over the middle.
        for y in 0..h {
            let t = y as f32 / h.max(1) as f32;
            let color = if t < 0.5 {
                mix(rgb(0x2A2A3A), rgb(0x55556A), t * 2.0)
            } else {
                mix(rgb(0x4A3A28), rgb(0x1E150C), (t - 0.5) * 2.0)
            };
            fb.hline(0, y, w, color);
        }
        let fov = 1.15_f32; // about 66 degrees
        let mut column = 0;
        while column < w {
            let offset = column as f32 / w.max(1) as f32 - 0.5;
            let ray = self.angle + offset * fov;
            let (dist, side, wall_x, cell) = self.cast(ray);
            let corrected = (dist * (offset * fov).cos()).max(0.05);
            let wall_h = (h as f32 / corrected).min(h as f32 * 3.0);
            let top = ((h as f32 - wall_h) / 2.0) as i32;
            let bottom = top + wall_h as i32;
            // Brick red, darker on one face, fading with distance, with mortar lines
            // from where along the wall the ray landed; the goal cell glows green.
            let shade = (1.15 - corrected * 0.14).clamp(0.18, 1.0) * if side == 0 { 1.0 } else { 0.68 };
            let brick = if cell == self.goal { rgb(0x2E8B57) } else { rgb(0x9C4A38) };
            let mortar = (wall_x * 4.0).fract() < 0.08;
            let color = mix(rgb(0x000000), if mortar { mix(brick, rgb(0xD8CFC0), 0.55) } else { brick }, shade);
            for x in column..(column + 2).min(w) {
                fb.vline(x, top.max(0), (bottom.min(h) - top.max(0)).max(0), color);
            }
            column += 2;
        }
    }

    /// Cast one ray (DDA over the grid). Returns the distance, which face was hit
    /// (0 for a vertical wall), where along that wall (0..1), and the cell hit.
    fn cast(&self, ray: f32) -> (f32, i32, f32, (i32, i32)) {
        let (dir_x, dir_y) = (ray.cos(), ray.sin());
        let mut cell = (self.pos.0.floor() as i32, self.pos.1.floor() as i32);
        let delta = (
            if dir_x == 0.0 { f32::INFINITY } else { (1.0 / dir_x).abs() },
            if dir_y == 0.0 { f32::INFINITY } else { (1.0 / dir_y).abs() },
        );
        let step = (if dir_x < 0.0 { -1 } else { 1 }, if dir_y < 0.0 { -1 } else { 1 });
        let mut side_dist = (
            if dir_x < 0.0 {
                (self.pos.0 - cell.0 as f32) * delta.0
            } else {
                (cell.0 as f32 + 1.0 - self.pos.0) * delta.0
            },
            if dir_y < 0.0 {
                (self.pos.1 - cell.1 as f32) * delta.1
            } else {
                (cell.1 as f32 + 1.0 - self.pos.1) * delta.1
            },
        );
        let mut side;
        loop {
            if side_dist.0 < side_dist.1 {
                side_dist.0 += delta.0;
                cell.0 += step.0;
                side = 0;
            } else {
                side_dist.1 += delta.1;
                cell.1 += step.1;
                side = 1;
            }
            if self.is_wall(cell.0, cell.1) {
                break;
            }
        }
        let dist = if side == 0 { side_dist.0 - delta.0 } else { side_dist.1 - delta.1 };
        let hit = (self.pos.0 + dir_x * dist, self.pos.1 + dir_y * dist);
        let wall_x = if side == 0 { hit.1.fract() } else { hit.0.fract() };
        (dist.max(0.01), side, wall_x.abs(), cell)
    }
}

// ---- 3D Pipes ----

type Cell3 = (i32, i32, i32);

struct PipeHead {
    cell: Cell3,
    dir: Cell3,
    /// 0..1 of the way into the next cell.
    progress: f32,
    hue: f32,
    /// Boxed in on every side; this pipe grows no further.
    stuck: bool,
}

struct Segment {
    from: Cell3,
    to: Cell3,
    hue: f32,
}

/// Pipes growing on a 3D grid, painted isometrically. Simplified next to the original:
/// two pipes, round joints, no teapot, and the frame clears and restarts when full.
struct Pipes {
    dims: Cell3,
    occupied: Vec<bool>,
    segments: Vec<Segment>,
    heads: Vec<PipeHead>,
    /// Seconds to admire a finished frame before clearing it; negative while growing.
    rest: f32,
}

impl Pipes {
    fn new(rng: &mut Rng, config: &Config) -> Pipes {
        // Density grows the frame the pipes fill.
        let grow = i32::from(config.density);
        let dims = (7 + grow, 5 + grow / 2, 4 + grow / 3);
        let mut pipes = Pipes {
            dims,
            occupied: vec![false; (dims.0 * dims.1 * dims.2) as usize],
            segments: Vec::new(),
            heads: Vec::new(),
            rest: -1.0,
        };
        pipes.restart(rng);
        pipes
    }

    fn index(&self, cell: Cell3) -> usize {
        ((cell.2 * self.dims.1 + cell.1) * self.dims.0 + cell.0) as usize
    }

    fn inside(&self, cell: Cell3) -> bool {
        cell.0 >= 0
            && cell.1 >= 0
            && cell.2 >= 0
            && cell.0 < self.dims.0
            && cell.1 < self.dims.1
            && cell.2 < self.dims.2
    }

    fn restart(&mut self, rng: &mut Rng) {
        self.occupied.iter_mut().for_each(|o| *o = false);
        self.segments.clear();
        self.heads.clear();
        self.rest = -1.0;
        for i in 0..2 {
            let cell = (
                rng.below(self.dims.0 as usize) as i32,
                rng.below(self.dims.1 as usize) as i32,
                rng.below(self.dims.2 as usize) as i32,
            );
            let index = self.index(cell);
            self.occupied[index] = true;
            self.heads.push(PipeHead {
                cell,
                dir: (1, 0, 0),
                progress: 0.0,
                hue: rng.range(0.0, 360.0) + i as f32 * 140.0,
                stuck: false,
            });
        }
    }

    /// The directions from `cell` into a free cell inside the frame.
    fn free_dirs(&self, cell: Cell3) -> Vec<Cell3> {
        [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
            .into_iter()
            .filter(|d| {
                let next = (cell.0 + d.0, cell.1 + d.1, cell.2 + d.2);
                self.inside(next) && !self.occupied[self.index(next)]
            })
            .collect()
    }

    fn step(&mut self, dt: f32, rng: &mut Rng) {
        if self.rest >= 0.0 {
            self.rest -= dt;
            if self.rest < 0.0 {
                self.restart(rng);
            }
            return;
        }
        for head_index in 0..self.heads.len() {
            if self.heads[head_index].stuck {
                continue;
            }
            self.heads[head_index].progress += dt * 3.2;
            while self.heads[head_index].progress >= 1.0 {
                self.heads[head_index].progress -= 1.0;
                let head = &self.heads[head_index];
                let next = (head.cell.0 + head.dir.0, head.cell.1 + head.dir.1, head.cell.2 + head.dir.2);
                if !self.inside(next) || self.occupied[self.index(next)] {
                    // Blocked (the other pipe may have taken the cell): turn into a
                    // free direction if there is one, else this pipe is done.
                    let free = self.free_dirs(self.heads[head_index].cell);
                    self.heads[head_index].progress = 0.0;
                    if free.is_empty() {
                        self.heads[head_index].stuck = true;
                    } else {
                        self.heads[head_index].dir = free[rng.below(free.len())];
                    }
                    break;
                }
                let segment = Segment { from: head.cell, to: next, hue: head.hue };
                self.segments.push(segment);
                let index = self.index(next);
                self.occupied[index] = true;
                self.heads[head_index].cell = next;
                // Choose the next direction: prefer going straight, as pipes do.
                let straight = self.heads[head_index].dir;
                let free = self.free_dirs(next);
                if free.is_empty() {
                    self.heads[head_index].progress = 0.0;
                    self.heads[head_index].stuck = true;
                    break;
                }
                self.heads[head_index].dir =
                    if free.contains(&straight) && rng.unit() < 0.62 { straight } else { free[rng.below(free.len())] };
            }
        }
        let any_growing = self.heads.iter().any(|head| !head.stuck);
        let full = self.occupied.iter().filter(|&&o| o).count() * 5 >= self.occupied.len() * 3;
        if full || !any_growing {
            self.rest = 2.5;
        }
    }

    fn paint(&self, fb: &mut Framebuffer) {
        fb.fill(Rect::new(0, 0, fb.width, fb.height), rgb(0x000000));
        let min_dim = fb.width.min(fb.height) as f32;
        let tile = min_dim / (self.dims.0 + self.dims.1) as f32 * 1.55;
        let (canvas_w, canvas_h) = (fb.width as f32, fb.height as f32);
        let project = |cell: (f32, f32, f32)| {
            let x = (cell.0 - self.dims.0 as f32 / 2.0) - (cell.1 - self.dims.1 as f32 / 2.0);
            let y = ((cell.0 - self.dims.0 as f32 / 2.0) + (cell.1 - self.dims.1 as f32 / 2.0)) * 0.5
                - (cell.2 - self.dims.2 as f32 / 2.0);
            ((canvas_w / 2.0 + x * tile * 0.87) as i32, (canvas_h / 2.0 + y * tile) as i32)
        };
        let radius = (tile * 0.22).max(1.0) as i32;
        let draw_segment = |fb: &mut Framebuffer, from: (f32, f32, f32), to: (f32, f32, f32), hue: f32| {
            let (a, b) = (project(from), project(to));
            line(fb, a, b, radius + 1, hsv(hue, 0.75, 0.30), 1.0);
            line(fb, a, b, radius, hsv(hue, 0.70, 0.78), 1.0);
            let shine = ((a.0 - radius / 2, a.1 - radius / 2), (b.0 - radius / 2, b.1 - radius / 2));
            line(fb, shine.0, shine.1, (radius / 3).max(0), hsv(hue, 0.35, 1.0), 0.8);
            disc(fb, b.0, b.1, radius + 1, hsv(hue, 0.70, 0.62), 1.0);
            disc(fb, b.0 - radius / 3, b.1 - radius / 3, (radius / 2).max(1), hsv(hue, 0.30, 1.0), 0.7);
        };
        // Back to front, so nearer pipes overlap farther ones.
        let mut order: Vec<usize> = (0..self.segments.len()).collect();
        order.sort_by_key(|&i| {
            let s = &self.segments[i];
            s.from.0 + s.from.1 + s.from.2
        });
        for index in order {
            let segment = &self.segments[index];
            let from = (segment.from.0 as f32, segment.from.1 as f32, segment.from.2 as f32);
            let to = (segment.to.0 as f32, segment.to.1 as f32, segment.to.2 as f32);
            draw_segment(fb, from, to, segment.hue);
        }
        if self.rest < 0.0 {
            for head in &self.heads {
                if head.progress > 0.0 {
                    let from = (head.cell.0 as f32, head.cell.1 as f32, head.cell.2 as f32);
                    let to = (
                        from.0 + head.dir.0 as f32 * head.progress,
                        from.1 + head.dir.1 as f32 * head.progress,
                        from.2 + head.dir.2 as f32 * head.progress,
                    );
                    draw_segment(fb, from, to, head.hue);
                }
            }
        }
    }
}

// ---- 3D Text ----

struct Text3d {
    /// Centre of the text, unit space, and its drift.
    pos: (f32, f32),
    velocity: (f32, f32),
    angle: f32,
}

impl Text3d {
    fn new(rng: &mut Rng) -> Text3d {
        Text3d {
            pos: (rng.range(0.35, 0.65), rng.range(0.35, 0.65)),
            velocity: (rng.range(0.03, 0.06), rng.range(0.02, 0.05)),
            angle: rng.range(0.0, std::f32::consts::TAU),
        }
    }

    fn step(&mut self, dt: f32) {
        self.angle += dt * 0.8;
        self.pos.0 += self.velocity.0 * dt;
        self.pos.1 += self.velocity.1 * dt;
        if !(0.38..=0.62).contains(&self.pos.0) {
            self.velocity.0 = -self.velocity.0;
            self.pos.0 = self.pos.0.clamp(0.38, 0.62);
        }
        if !(0.30..=0.70).contains(&self.pos.1) {
            self.velocity.1 = -self.velocity.1;
            self.pos.1 = self.pos.1.clamp(0.30, 0.70);
        }
    }

    fn paint(&self, fb: &mut Framebuffer, config: &Config, anim: f32) {
        fb.fill(Rect::new(0, 0, fb.width, fb.height), rgb(0x000000));
        let text = if config.text.trim().is_empty() { "Frutivia" } else { config.text.trim() };
        let ink = text_ink(text);
        if ink.points.is_empty() {
            return;
        }
        // Fit the text into most of the width, squashing it as it "turns" (the classic
        // rotated about its vertical axis; here the squash plus a swinging extrusion
        // direction gives the same feel without a 3D pipeline).
        let squash = 0.35 + 0.65 * self.angle.cos().abs();
        let scale = (fb.width as f32 * 0.78 / ink.width.max(1) as f32)
            .min(fb.height as f32 * 0.42 / ink.height.max(1) as f32)
            .max(0.1);
        let dest_w = ((ink.width as f32 * scale * squash) as i32).max(1);
        let dest_h = ((ink.height as f32 * scale) as i32).max(1);
        let centre = at(fb, self.pos.0, self.pos.1);
        // Never let the drift push the text off the canvas.
        let origin = (
            (centre.0 - dest_w / 2).clamp(2, (fb.width - dest_w - 2).max(2)),
            (centre.1 - dest_h / 2).clamp(2, (fb.height - dest_h - 2).max(2)),
        );
        let depth = (dest_h as f32 * 0.16).max(2.0);
        let (ox, oy) = (self.angle.sin() * depth, depth * 0.45);
        let hue = anim * 14.0;
        // Extrusion layers, back to front, then the lit face.
        let layers = 10;
        for layer in (0..=layers).rev() {
            let t = layer as f32 / layers as f32;
            let offset = (origin.0 + (ox * t) as i32, origin.1 + (oy * t) as i32);
            if layer == 0 {
                stamp_ink_gradient(fb, &ink, offset, dest_w, dest_h, hue);
            } else {
                stamp_ink(fb, &ink, offset, dest_w, dest_h, hsv(hue, 0.75, 0.55 - t * 0.35));
            }
        }
    }
}

/// The ink of a line of text in the core's stored font, as points in a small box.
struct Ink {
    points: Vec<(i32, i32)>,
    width: i32,
    height: i32,
}

fn text_ink(text: &str) -> Ink {
    let font = crate::text::ms_sans_serif();
    let width = font.measure(text).max(1);
    let mut mask = Framebuffer::new(width, font.height, 0);
    font.draw(&mut mask, 0, 0, text, rgb(0xFFFFFF));
    let mut points = Vec::new();
    for y in 0..mask.height {
        for x in 0..mask.width {
            if mask.get(x, y) != 0 {
                points.push((x, y));
            }
        }
    }
    Ink { points, width, height: font.height }
}

/// Stamp text ink scaled into a `dest_w`×`dest_h` box at `origin`, one colour.
fn stamp_ink(fb: &mut Framebuffer, ink: &Ink, origin: (i32, i32), dest_w: i32, dest_h: i32, color: u32) {
    let block_w = (dest_w / ink.width.max(1)).max(1);
    let block_h = (dest_h / ink.height.max(1)).max(1);
    for &(x, y) in &ink.points {
        let dx = origin.0 + x * dest_w / ink.width.max(1);
        let dy = origin.1 + y * dest_h / ink.height.max(1);
        fb.fill(Rect::new(dx, dy, block_w, block_h), color);
    }
}

/// `stamp_ink` with the colour sweeping down the letters, as the lit face of 3D Text.
fn stamp_ink_gradient(fb: &mut Framebuffer, ink: &Ink, origin: (i32, i32), dest_w: i32, dest_h: i32, hue: f32) {
    let block_w = (dest_w / ink.width.max(1)).max(1);
    let block_h = (dest_h / ink.height.max(1)).max(1);
    for &(x, y) in &ink.points {
        let dx = origin.0 + x * dest_w / ink.width.max(1);
        let dy = origin.1 + y * dest_h / ink.height.max(1);
        let v = y as f32 / ink.height.max(1) as f32;
        fb.fill(Rect::new(dx, dy, block_w, block_h), hsv(hue + v * 50.0, 0.45 + v * 0.35, 1.0 - v * 0.25));
    }
}

// ---- Photos ----

struct Photos {
    photos: Vec<Framebuffer>,
    index: usize,
    in_slide: f32,
}

impl Photos {
    fn new() -> Photos {
        Photos { photos: Vec::new(), index: 0, in_slide: 0.0 }
    }

    /// Seconds each picture stays (the speed setting, 1 slow to 10 brisk).
    fn slide_seconds(config: &Config) -> f32 {
        (12 - i32::from(config.speed.clamp(1, 10))) as f32
    }

    fn step(&mut self, dt: f32, config: &Config) {
        if self.photos.is_empty() {
            return;
        }
        self.in_slide += dt;
        if self.in_slide >= Self::slide_seconds(config) {
            self.in_slide = 0.0;
            self.index = (self.index + 1) % self.photos.len();
        }
    }

    fn paint(&self, fb: &mut Framebuffer, config: &Config) {
        if self.photos.is_empty() {
            // Honest placeholder until the host supplies pictures.
            gradient(fb, rgb(0x24344D), rgb(0x0D1524));
            let frame = Rect::new(fb.width / 6, fb.height / 6, fb.width * 2 / 3, fb.height * 2 / 3);
            fb.frame(frame, rgb(0x8FB6D9), rgb(0x3D5A78));
            let ink = text_ink("Photos");
            let dest_w = (fb.width / 3).max(1);
            let dest_h = (dest_w * ink.height / ink.width.max(1)).max(1);
            stamp_ink(fb, &ink, (fb.width / 2 - dest_w / 2, fb.height / 2 - dest_h / 2), dest_w, dest_h, rgb(0xDCE9F5));
            return;
        }
        let slide = Self::slide_seconds(config);
        let progress = (self.in_slide / slide).clamp(0.0, 1.0);
        let current = &self.photos[self.index % self.photos.len()];
        // A slow zoom (and a gentle pan, alternating by picture) while it is up.
        let zoom = 1.0 + progress * 0.08;
        let pan = if self.index % 2 == 0 { progress - 0.5 } else { 0.5 - progress };
        draw_cover(fb, current, zoom, pan, 1.0);
        // Cross-fade into the next picture over the last second.
        let fade = ((self.in_slide - (slide - 1.0)).clamp(0.0, 1.0)) as f32;
        if fade > 0.0 && self.photos.len() > 1 {
            let next = &self.photos[(self.index + 1) % self.photos.len()];
            draw_cover(fb, next, 1.0, -0.5 * if (self.index + 1) % 2 == 0 { 1.0 } else { -1.0 }, fade);
        }
    }
}

/// Draw `image` covering the whole canvas (centre-cropped), zoomed by `zoom`, panned
/// by `pan` (-0.5..0.5 of the spare width), blended by `alpha`.
fn draw_cover(fb: &mut Framebuffer, image: &Framebuffer, zoom: f32, pan: f32, alpha: f32) {
    if image.width <= 0 || image.height <= 0 {
        return;
    }
    let scale = (fb.width as f32 / image.width as f32).max(fb.height as f32 / image.height as f32) * zoom.max(1.0);
    let visible_w = fb.width as f32 / scale;
    let visible_h = fb.height as f32 / scale;
    let spare_x = (image.width as f32 - visible_w).max(0.0);
    let origin_x = spare_x * (0.5 + pan * 0.6).clamp(0.0, 1.0);
    let origin_y = (image.height as f32 - visible_h).max(0.0) / 2.0;
    for y in 0..fb.height {
        let sy = (origin_y + y as f32 / scale) as i32;
        for x in 0..fb.width {
            let sx = (origin_x + x as f32 / scale) as i32;
            let color = image.get(sx.clamp(0, image.width - 1), sy.clamp(0, image.height - 1));
            blend_pixel(fb, x, y, color, alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: SaverId, seed: u64, seconds: f32) -> Saver {
        let mut saver = Saver::new(id, seed, default_config(id));
        let steps = (seconds * 60.0) as usize;
        for _ in 0..steps {
            saver.step(1.0 / 60.0);
        }
        saver
    }

    fn painted(saver: &Saver, w: i32, h: i32) -> Framebuffer {
        let mut fb = Framebuffer::new(w, h, rgb(0xFF00FF));
        saver.paint(&mut fb, None);
        fb
    }

    #[test]
    fn catalogue_has_no_duplicates_and_every_saver_belongs_somewhere() {
        let mut ids: Vec<SaverId> = catalog().iter().map(|entry| entry.id).collect();
        ids.sort_by_key(|id| id.slug());
        ids.dedup();
        assert_eq!(ids.len(), SaverId::ALL.len(), "each saver once in the catalogue");
        let mut slugs: Vec<&str> = catalog().iter().map(|entry| entry.id.slug()).collect();
        slugs.sort_unstable();
        slugs.dedup();
        assert_eq!(slugs.len(), catalog().len(), "slugs are unique");
        for entry in catalog() {
            assert!(!entry.eras.is_empty(), "{} has an era", entry.name);
            assert!(!entry.description.is_empty(), "{} has a description", entry.name);
            assert!(!entry.settings.is_empty(), "{} has settings", entry.name);
            assert_eq!(SaverId::from_slug(entry.id.slug()), Some(entry.id));
            assert_eq!(info(entry.id).id, entry.id);
        }
        assert_eq!(SaverId::from_slug("nope"), None);
    }

    #[test]
    fn savers_are_offered_by_their_own_generation() {
        let names = |era: SaverEra| for_era(era).iter().map(|entry| entry.id).collect::<Vec<_>>();
        let win95 = names(SaverEra::Win95);
        for id in [SaverId::Starfield, SaverId::FlyingWindows, SaverId::Maze, SaverId::Mystify, SaverId::Pipes] {
            assert!(win95.contains(&id), "{id:?} in 95");
        }
        for id in [SaverId::Ribbons, SaverId::Bubbles, SaverId::Photos, SaverId::Aurora, SaverId::Text3d] {
            assert!(!win95.contains(&id), "{id:?} not in 95");
        }
        let win7 = names(SaverEra::Win7);
        for id in [SaverId::Mystify, SaverId::Ribbons, SaverId::Bubbles, SaverId::Photos] {
            assert!(win7.contains(&id), "{id:?} in 7");
        }
        for id in [SaverId::Starfield, SaverId::Maze, SaverId::Pipes, SaverId::Aurora] {
            assert!(!win7.contains(&id), "{id:?} not in 7");
        }
        assert!(available_in(SaverId::Aurora, SaverEra::WinVista));
        assert!(available_in(SaverId::Beziers, SaverEra::Win2000));
        assert!(available_in(SaverId::Text3d, SaverEra::WinXp));
        for era in SaverEra::ALL {
            let mut offered = names(era);
            let count = offered.len();
            offered.sort_by_key(|id| id.slug());
            offered.dedup();
            assert_eq!(offered.len(), count, "no duplicates in {}", era.title());
            assert!(!offered.is_empty(), "{} offers something", era.title());
        }
        // A Bevel look maps onto the generation whose savers it should offer.
        assert_eq!(SaverEra::from_look(Era::Win95, BarStyle::Classic), SaverEra::Win95);
        assert_eq!(SaverEra::from_look(Era::Win2000, BarStyle::Xp), SaverEra::WinXp);
        assert_eq!(SaverEra::from_look(Era::Win2000, BarStyle::Vista), SaverEra::WinVista);
        assert_eq!(SaverEra::from_look(Era::Win2000, BarStyle::Seven), SaverEra::Win7);
    }

    #[test]
    fn config_round_trips_and_tames_bad_values() {
        let config = Config { speed: 8, density: 3, text: "O vidro voltou = sim".to_string() };
        assert_eq!(Config::parse(SaverId::Text3d, &config.to_text()), config);
        // Defaults fill what the file does not say; junk is ignored, numbers clamped.
        let parsed = Config::parse(SaverId::Text3d, "speed = 99\ndensity = soon\nnonsense\n= 4\n");
        assert_eq!(parsed.speed, 10);
        assert_eq!(parsed.density, default_config(SaverId::Text3d).density);
        assert_eq!(parsed.text, "Frutivia");
        let parsed = Config::parse(SaverId::Starfield, "speed = -2\ntext = ignored here\n");
        assert_eq!(parsed.speed, 1);
        assert_eq!(Config { speed: 0, density: 250, text: "a\nb".to_string() }.sanitized().speed, 1);
        assert_eq!(Config { speed: 5, density: 5, text: "x".repeat(100) }.sanitized().text.len(), 64);
        assert_eq!(default_config(SaverId::Text3d).speed_factor(), 1.0);
    }

    #[test]
    fn same_seed_same_frames_different_seed_different_sky() {
        for id in SaverId::ALL {
            let a = painted(&run(id, 42, 2.0), 160, 120);
            let b = painted(&run(id, 42, 2.0), 160, 120);
            let differing = a.pixels.iter().zip(&b.pixels).filter(|(x, y)| x != y).count();
            assert_eq!(differing, 0, "{id:?} is deterministic");
        }
        let a = painted(&run(SaverId::Starfield, 1, 1.0), 160, 120);
        let b = painted(&run(SaverId::Starfield, 2, 1.0), 160, 120);
        assert!(a.pixels.iter().zip(&b.pixels).any(|(x, y)| x != y), "the seed matters");
        let a = painted(&run(SaverId::Mystify, 1, 1.0), 160, 120);
        let b = painted(&run(SaverId::Mystify, 2, 1.0), 160, 120);
        assert!(a.pixels.iter().zip(&b.pixels).any(|(x, y)| x != y), "the seed matters for Mystify too");
    }

    #[test]
    fn stepping_advances_time_and_the_picture() {
        for id in SaverId::ALL {
            let mut saver = Saver::new(id, 7, default_config(id));
            if id == SaverId::Photos {
                // A patterned picture, so the slow zoom visibly moves it.
                let mut picture = Framebuffer::new(48, 36, 0);
                for y in 0..36 {
                    for x in 0..48 {
                        picture.set(x, y, hsv(x as f32 * 7.0, 0.8, 0.4 + y as f32 / 60.0));
                    }
                }
                assert!(saver.set_photos(vec![picture]));
            }
            let before = painted(&saver, 160, 120);
            for _ in 0..180 {
                saver.step(1.0 / 60.0);
            }
            assert_eq!(saver.frames(), 180, "{id:?} counted its steps");
            assert!((saver.elapsed() - 3.0).abs() < 0.01, "{id:?} elapsed");
            let after = painted(&saver, 160, 120);
            let changed = before.pixels.iter().zip(&after.pixels).filter(|(a, b)| a != b).count();
            assert!(changed > 0, "{id:?} moved");
        }
    }

    #[test]
    fn painting_covers_the_canvas_and_survives_tiny_ones() {
        for id in SaverId::ALL {
            let saver = run(id, 9, 1.5);
            let fb = painted(&saver, 96, 72);
            assert!(fb.pixels.iter().all(|&p| p != rgb(0xFF00FF)), "{id:?} paints its whole canvas");
            let colours: std::collections::HashSet<u32> = fb.pixels.iter().copied().collect();
            assert!(colours.len() > 4, "{id:?} paints more than a flat fill ({} colours)", colours.len());
            for (w, h) in [(0, 0), (1, 1), (3, 2), (2, 40), (40, 2)] {
                let mut tiny = Framebuffer::new(w, h, 0);
                saver.paint(&mut tiny, None); // must not panic or write out of bounds
                assert_eq!(tiny.pixels.len(), (w * h) as usize);
            }
        }
    }

    #[test]
    fn wild_steps_are_tamed() {
        let mut saver = Saver::new(SaverId::Bubbles, 3, default_config(SaverId::Bubbles));
        saver.step(f32::NAN);
        saver.step(-1.0);
        saver.step(0.0);
        assert_eq!(saver.frames(), 0);
        saver.step(60.0);
        assert_eq!(saver.frames(), 1);
        assert!((saver.elapsed() - MAX_DT).abs() < f32::EPSILON);
        let _ = painted(&saver, 64, 48);
    }

    #[test]
    fn density_and_speed_settings_reach_the_animation() {
        let sparse = Saver::new(SaverId::Starfield, 5, Config { speed: 5, density: 1, text: String::new() });
        let dense = Saver::new(SaverId::Starfield, 5, Config { speed: 5, density: 10, text: String::new() });
        let count = |saver: &Saver| match &saver.inner {
            Inner::Starfield(s) => s.stars.len(),
            _ => unreachable!(),
        };
        assert!(count(&dense) > count(&sparse) * 3);
        // At speed 10 the stars fall twice as far as at speed 5 in the same host time.
        let fall = |speed: u8| {
            let mut saver = Saver::new(SaverId::Starfield, 5, Config { speed, density: 5, text: String::new() });
            for _ in 0..30 {
                saver.step(1.0 / 60.0);
            }
            match &saver.inner {
                Inner::Starfield(s) => s.stars.iter().map(|star| star.z).sum::<f32>(),
                _ => unreachable!(),
            }
        };
        assert!(fall(10) < fall(5), "faster setting, nearer stars");
    }

    #[test]
    fn the_maze_is_solvable_and_the_walk_progresses() {
        let mut saver = Saver::new(SaverId::Maze, 11, default_config(SaverId::Maze));
        let (start_pos, path_len) = match &saver.inner {
            Inner::Maze(m) => {
                assert!(m.path.len() > 10, "a real path, not a corridor");
                assert_eq!(m.path.first(), Some(&(1.5, 1.5)));
                assert_eq!(m.path.last(), Some(&(13.5, 13.5)), "the path ends at the goal");
                assert!(!m.is_wall(1, 1) && !m.is_wall(13, 13));
                assert!(m.is_wall(0, 0), "the border is wall");
                (m.pos, m.path.len())
            }
            _ => unreachable!(),
        };
        for _ in 0..600 {
            saver.step(1.0 / 60.0);
        }
        match &saver.inner {
            Inner::Maze(m) => {
                assert!(m.pos != start_pos, "the walker moved");
                assert!(
                    m.waypoint > 1 || m.mazes_walked > 0,
                    "and followed the path (waypoint {} of {path_len})",
                    m.waypoint
                );
                assert!(!m.is_wall(m.pos.0.floor() as i32, m.pos.1.floor() as i32), "never inside a wall");
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn pipes_grow_inside_their_frame_and_restart() {
        let mut saver = Saver::new(SaverId::Pipes, 13, default_config(SaverId::Pipes));
        for _ in 0..240 {
            saver.step(1.0 / 60.0);
        }
        match &saver.inner {
            Inner::Pipes(p) => {
                assert!(p.segments.len() > 10, "pipes grew: {}", p.segments.len());
                for segment in &p.segments {
                    assert!(p.inside(segment.from) && p.inside(segment.to));
                    let step = (segment.to.0 - segment.from.0).abs()
                        + (segment.to.1 - segment.from.1).abs()
                        + (segment.to.2 - segment.from.2).abs();
                    assert_eq!(step, 1, "segments join neighbouring cells");
                }
                let occupied = p.occupied.iter().filter(|&&o| o).count();
                assert!(occupied >= p.segments.len(), "every segment end is occupied");
            }
            _ => unreachable!(),
        }
        // Long enough, the frame fills, rests and starts over without panicking.
        for _ in 0..60 * 120 {
            saver.step(1.0 / 60.0);
        }
        let _ = painted(&saver, 128, 96);
    }

    #[test]
    fn photos_sequences_what_the_host_gives_it() {
        let mut saver = Saver::new(SaverId::Photos, 1, default_config(SaverId::Photos));
        let red = Framebuffer::new(8, 8, rgb(0xFF0000));
        let green = Framebuffer::new(8, 8, rgb(0x00FF00));
        let blue = Framebuffer::new(8, 8, rgb(0x0000FF));
        assert!(saver.set_photos(vec![red, green, blue]));
        let centre = |saver: &Saver| painted(saver, 64, 48).get(32, 24);
        assert_eq!(centre(&saver), rgb(0xFF0000));
        // Default speed 5: seven seconds a picture. Step just past one change.
        for _ in 0..60 * 8 {
            saver.step(1.0 / 60.0);
        }
        assert_eq!(centre(&saver), rgb(0x00FF00), "advanced to the second picture");
        for _ in 0..60 * 14 {
            saver.step(1.0 / 60.0);
        }
        assert_eq!(centre(&saver), rgb(0xFF0000), "and wrapped around");
        // Other savers refuse pictures.
        let mut stars = Saver::new(SaverId::Starfield, 1, default_config(SaverId::Starfield));
        assert!(!stars.set_photos(vec![Framebuffer::new(4, 4, 0)]));
    }

    #[test]
    fn flying_windows_keep_their_count_and_stay_in_range() {
        let mut saver = run(SaverId::FlyingWindows, 17, 20.0);
        match &saver.inner {
            Inner::FlyingWindows(s) => {
                assert_eq!(s.windows.len(), 4 + 5 * 3);
                for window in &s.windows {
                    assert!((0.14..=1.0).contains(&window.z), "z in range: {}", window.z);
                }
            }
            _ => unreachable!(),
        }
        saver.step(1.0 / 60.0);
        let _ = painted(&saver, 200, 150);
    }

    #[test]
    fn text_saver_uses_the_configured_text() {
        let config = Config { speed: 5, density: 5, text: "Bevel".to_string() };
        let mut saver = Saver::new(SaverId::Text3d, 19, config);
        for _ in 0..60 {
            saver.step(1.0 / 60.0);
        }
        let fb = painted(&saver, 320, 200);
        let lit = fb.pixels.iter().filter(|&&p| p != rgb(0x000000)).count();
        assert!(lit > 500, "the text is really drawn ({lit} lit pixels)");
        // Empty text falls back instead of painting nothing.
        let empty = Saver::new(SaverId::Text3d, 19, Config { speed: 5, density: 5, text: String::new() });
        let fb = painted(&empty, 320, 200);
        assert!(fb.pixels.iter().any(|&p| p != rgb(0x000000)));
    }
}
