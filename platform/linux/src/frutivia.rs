//! The Frutivia flavor (v6): Frutivia OS's own identity over the same Linux
//! platform layer the generic flavors use — aqua Glass/Liquid Glass, the
//! saturated "Operadora" orb (orb D) as the Start button, a true two-column
//! Start menu, Ocean-soft optional sounds. Everything here is drawn by code
//! in this file: no picture comes from the generic art pack (it is never
//! installed for this flavor, see `main`, and the Frutivia-only build does
//! not even link it, lot 8), so a Frutivia ISO carrying this bar carries no
//! Microsoft art. Its letters are its own too (`letters`). Real data is the same as the generic
//! flavors': `.desktop` programs, the window manager's windows, the
//! StatusNotifier tray, the system clock — only the painting, the menu's
//! shape and its words are Frutivia's own.
//!
//! Words: English first, Portuguese complete (`--lang pt` or a Portuguese
//! `$LANG`). Panromana, Pangermanika and Pansinika/Tongmun are wired as
//! language choices whose labels still fall back to English: their words are
//! Athrio's to coin, and this file does not invent translations in them.
//! The one line already decided, the signature "La vida nova es bona.", is
//! shown as-is in every language.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::layout::BarLayout;
use bevel_core::paint::{Bar, Menu, MenuEntry, MenuLayout, MenuStyle, PointerPart, TaskState};
use bevel_core::scale;
use bevel_core::text::{escape_access_keys, Font};

use crate::apps::DesktopApp;
use crate::startmenu::MenuAction;
use crate::{demo, icons, MenuRender};

/// The bar's height in 1x pixels: the 7 style's 40, so strut, exclusive
/// zone and menu room arithmetic are the ones already proved.
pub const BAR_HEIGHT: i32 = 40;

/// The flavor's own letters, regular and bold (lot 8): rasterized from Noto
/// Sans (SIL OFL 1.1, `frutivia_letters/LICENSE-OFL.txt`) by
/// `tools/make-frutivia-letters.py`, never the core's stored letters — those
/// were made from Windows' fonts and live in bevel-art, which the
/// Frutivia-only build does not link. Both builds draw the flavor with
/// these, so the flavor looks the same in each.
pub fn letters() -> (Font, Font) {
    let read = |bytes: &[u8], bold: bool| {
        Font::from_stored_gray(bytes, "Frutivia Sans", bold).expect("the flavor's own letters read back")
    };
    (
        read(include_bytes!("frutivia_letters/regular.gray"), false),
        read(include_bytes!("frutivia_letters/bold.gray"), true),
    )
}

// ---------------------------------------------------------------- language

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Pt,
    /// Athrio's shared languages: selectable, labels fall back to English
    /// until he coins them (see the module note).
    Panromana,
    Pangermanika,
    Pansinika,
}

impl Lang {
    pub fn parse(word: &str) -> Option<Lang> {
        let word = word.to_ascii_lowercase();
        let word = word.split(['_', '-', '.']).next().unwrap_or("");
        match word {
            "en" | "english" => Some(Lang::En),
            "pt" | "portugues" | "português" => Some(Lang::Pt),
            "panromana" => Some(Lang::Panromana),
            "pangermanika" => Some(Lang::Pangermanika),
            "pansinika" | "tongmun" => Some(Lang::Pansinika),
            _ => None,
        }
    }
    /// The language a run speaks: `--lang` when given, else a Portuguese
    /// `$LANG`/`$LC_MESSAGES`/`$LC_ALL`, else English (English is the main
    /// language of Frutivia's public surfaces).
    pub fn detect(flag: Option<&str>) -> Lang {
        if let Some(lang) = flag.and_then(Lang::parse) {
            return lang;
        }
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(value) = std::env::var(var) {
                if value.to_ascii_lowercase().starts_with("pt") {
                    return Lang::Pt;
                }
                if !value.is_empty() {
                    break;
                }
            }
        }
        Lang::En
    }
    pub fn slug(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Pt => "pt",
            Lang::Panromana => "panromana",
            Lang::Pangermanika => "pangermanika",
            Lang::Pansinika => "pansinika",
        }
    }
}

static LANG: OnceLock<Lang> = OnceLock::new();

pub fn set_lang(lang: Lang) {
    let _ = LANG.set(lang);
}

pub fn lang() -> Lang {
    *LANG.get_or_init(|| Lang::detect(None))
}

/// Every word the Frutivia menu shows. One struct per language so a missing
/// translation is a compile error, not a silent gap.
pub struct Labels {
    pub all_programs: &'static str,
    pub search: &'static str,
    pub home: &'static str,
    pub documents: &'static str,
    pub pictures: &'static str,
    pub music: &'static str,
    pub downloads: &'static str,
    pub settings: &'static str,
    pub hide_bar: &'static str,
    pub sleep: &'static str,
    pub restart: &'static str,
    pub shut_down: &'static str,
    pub empty: &'static str,
    pub more: &'static str,
}

pub fn labels(lang: Lang) -> Labels {
    match lang {
        Lang::Pt => Labels {
            all_programs: "Todos os programas",
            search: "Buscar programas e arquivos",
            home: "Pasta pessoal",
            documents: "Documentos",
            pictures: "Imagens",
            music: "Música",
            downloads: "Downloads",
            settings: "Configurações",
            hide_bar: "Ocultar barra",
            sleep: "Suspender",
            restart: "Reiniciar",
            shut_down: "Desligar",
            empty: "(Vazio)",
            more: "mais...",
        },
        // English, and the shared languages until Athrio coins their words.
        _ => Labels {
            all_programs: "All Programs",
            search: "Search programs and files",
            home: "Home",
            documents: "Documents",
            pictures: "Pictures",
            music: "Music",
            downloads: "Downloads",
            settings: "Settings",
            hide_bar: "Hide bar",
            sleep: "Sleep",
            restart: "Restart",
            shut_down: "Shut down",
            empty: "(Empty)",
            more: "more...",
        },
    }
}

/// The signature line, already decided by Athrio; shown in every language.
pub const SIGNATURE: &str = "La vida nova es bona.";

// ------------------------------------------------------------------- sound

static SOUND: AtomicBool = AtomicBool::new(false);

/// Ocean-soft interface sound is off until `--sound` asks for it, and
/// `--no-sound` always wins: sound accessibility is a requirement, so the
/// bar is silent by default and never surprises.
pub fn set_sound(on: bool) {
    SOUND.store(on, Ordering::Relaxed);
}

pub fn sound_on() -> bool {
    SOUND.load(Ordering::Relaxed)
}

/// The Ocean click as WAV bytes, synthesized: two soft sine partials a
/// fifth apart (E5 over A4, low and round, nothing shrill), a slow attack
/// and a long gentle decay, peak well under full scale. Pure, so the test
/// can measure duration, peak and pitch without a sound card.
pub fn ocean_click_wav() -> Vec<u8> {
    const RATE: u32 = 44_100;
    const SECONDS: f32 = 0.28;
    let frames = (RATE as f32 * SECONDS) as usize;
    let mut samples = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f32 / RATE as f32;
        // Slow attack (12 ms) so there is no click transient, then an
        // exponential decay; the ear hears a droplet, not a beep.
        let attack = (t / 0.012).min(1.0);
        let decay = (-t * 14.0).exp();
        let env = attack * attack * decay;
        let tone = (std::f32::consts::TAU * 440.0 * t).sin() * 0.55
            + (std::f32::consts::TAU * 659.25 * t).sin() * 0.30
            + (std::f32::consts::TAU * 880.0 * t).sin() * 0.10;
        // Peak stays around a quarter of full scale: quiet by design.
        samples.push((tone * env * 0.26 * i16::MAX as f32) as i16);
    }
    let data_len = (samples.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

/// Plays the Ocean click when sound is on: the WAV is written once to the
/// cache folder and handed to the first player the system offers
/// (`pw-play`, `paplay`, `aplay`), detached. No player, no sound, no
/// error — the log says so once per call at most.
pub fn play_click() {
    if !sound_on() {
        return;
    }
    static PATH: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    let path = PATH.get_or_init(|| {
        let dir = std::env::var_os("XDG_CACHE_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
            .unwrap_or_else(std::env::temp_dir)
            .join("bevel-frutivia");
        std::fs::create_dir_all(&dir).ok()?;
        let path = dir.join("ocean-click.wav");
        std::fs::write(&path, ocean_click_wav()).ok()?;
        Some(path)
    });
    let Some(path) = path else {
        println!("sound: cannot write the Ocean click; staying silent");
        return;
    };
    for player in ["pw-play", "paplay", "aplay"] {
        let spawned = std::process::Command::new(player)
            .arg(path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        match spawned {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return;
            }
            Err(_) => continue,
        }
    }
    println!("sound: no pw-play/paplay/aplay found; staying silent");
}

// ------------------------------------------------------------- paint basics

fn rgb(r: u32, g: u32, b: u32) -> u32 {
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

/// `a` over `b` with `alpha` 0..=255 of `a` showing.
fn mix(a: u32, b: u32, alpha: u32) -> u32 {
    let ch = |shift: u32| {
        let (x, y) = ((a >> shift) & 0xFF, (b >> shift) & 0xFF);
        (x * alpha + y * (255 - alpha) + 127) / 255
    };
    rgb(ch(16), ch(8), ch(0))
}

/// A vertical glass gradient with the Frutiger-Aero shine: bright at the
/// top, a light band just under the top edge, deep aqua at the bottom.
fn glass_gradient(fb: &mut Framebuffer, r: Rect, top: u32, mid: u32, bottom: u32) {
    for y in 0..r.h {
        let t = if r.h > 1 { y as f32 / (r.h - 1) as f32 } else { 0.0 };
        let color = if t < 0.45 {
            mix(mid, top, ((t / 0.45) * 255.0) as u32)
        } else {
            mix(bottom, mid, (((t - 0.45) / 0.55) * 255.0) as u32)
        };
        fb.hline(r.x, r.y + y, r.w, color);
    }
    // The shine: a soft white wash over the top third, fading down.
    let shine_h = (r.h / 3).max(1);
    for y in 0..shine_h {
        let alpha = 70 - (y * 70 / shine_h);
        for x in r.x..r.right() {
            let under = fb.get(x, r.y + y);
            fb.set(x, r.y + y, mix(rgb(255, 255, 255), under, alpha as u32));
        }
    }
}

/// Fills a rounded rectangle (corner radius `rad`) with a glass gradient
/// and a one-pixel glass edge: bright on top, deep below.
fn glass_panel(fb: &mut Framebuffer, r: Rect, rad: i32, top: u32, mid: u32, bottom: u32) {
    for y in r.y..r.bottom() {
        let inset = corner_inset(r, rad, y);
        if inset * 2 >= r.w {
            continue;
        }
        let row = Rect::new(r.x + inset, y, r.w - inset * 2, 1);
        let t = if r.h > 1 { (y - r.y) as f32 / (r.h - 1) as f32 } else { 0.0 };
        let color = if t < 0.45 {
            mix(mid, top, ((t / 0.45) * 255.0) as u32)
        } else {
            mix(bottom, mid, (((t - 0.45) / 0.55) * 255.0) as u32)
        };
        fb.fill(row, color);
    }
    // Shine over the top third, inside the corners.
    let shine_h = (r.h / 3).max(1);
    for y in r.y..(r.y + shine_h).min(r.bottom()) {
        let inset = corner_inset(r, rad, y);
        let alpha = 64 - ((y - r.y) * 64 / shine_h);
        for x in (r.x + inset)..(r.right() - inset) {
            let under = fb.get(x, y);
            fb.set(x, y, mix(rgb(255, 255, 255), under, alpha as u32));
        }
    }
    // Edge: light catching the top and sides, shadow under the bottom.
    for y in r.y..r.bottom() {
        let inset = corner_inset(r, rad, y);
        if inset * 2 >= r.w {
            continue;
        }
        let edge = if y == r.y {
            rgb(225, 252, 255)
        } else if y == r.bottom() - 1 {
            rgb(4, 62, 78)
        } else {
            mix(rgb(190, 240, 248), fb.get(r.x + inset, y), 150)
        };
        fb.set(r.x + inset, y, edge);
        fb.set(r.right() - inset - 1, y, edge);
    }
    let top_inset = corner_inset(r, rad, r.y);
    fb.hline(r.x + top_inset, r.y, r.w - top_inset * 2, rgb(235, 253, 255));
    let bot_inset = corner_inset(r, rad, r.bottom() - 1);
    fb.hline(r.x + bot_inset, r.bottom() - 1, r.w - bot_inset * 2, rgb(4, 62, 78));
}

/// How far a rounded rect's row `y` is inset by its corners.
fn corner_inset(r: Rect, rad: i32, y: i32) -> i32 {
    let rad = rad.min(r.h / 2).min(r.w / 2).max(0);
    let dy = if y < r.y + rad {
        r.y + rad - y
    } else if y >= r.bottom() - rad {
        y - (r.bottom() - rad - 1)
    } else {
        return 0;
    };
    // Circle: inset = rad - sqrt(rad^2 - dy^2), dy in 1..=rad.
    let inside = (rad * rad - dy * dy).max(0) as f32;
    rad - inside.sqrt() as i32
}

/// A translucent white wash inside a rounded rect (hover/active glass).
fn wash(fb: &mut Framebuffer, r: Rect, rad: i32, color: u32, alpha: u32) {
    for y in r.y..r.bottom() {
        let inset = corner_inset(r, rad, y);
        for x in (r.x + inset)..(r.right() - inset) {
            let under = fb.get(x, y);
            fb.set(x, y, mix(color, under, alpha));
        }
    }
}

/// Draws `icon` fitted into `box_` (nearest neighbour: the painting is 1x
/// and enlarged whole, as every look here is).
fn draw_icon_fitted(fb: &mut Framebuffer, icon: &Icon, box_: Rect) {
    if icon.width <= 0 || icon.height <= 0 {
        return;
    }
    let side = box_.w.min(box_.h);
    let scaled = icon.downscaled(side);
    // downscaled only shrinks; a smaller icon is enlarged by hand.
    if scaled.width == side {
        fb.draw_icon(&scaled, box_.x + (box_.w - side) / 2, box_.y + (box_.h - side) / 2);
        return;
    }
    for y in 0..side {
        for x in 0..side {
            let sx = x * icon.width / side;
            let sy = y * icon.height / side;
            let src = icon.pixels[(sy * icon.width + sx) as usize];
            if src >> 24 > 0 {
                let (px, py) = (box_.x + (box_.w - side) / 2 + x, box_.y + (box_.h - side) / 2 + y);
                let under = fb.get(px, py);
                fb.set(px, py, mix(src | 0xFF00_0000, under, src >> 24));
            }
        }
    }
}

/// Text with a soft shadow, as glass wants; returns the width.
fn text_shadow(fb: &mut Framebuffer, font: &Font, x: i32, y: i32, text: &str, color: u32) -> i32 {
    font.draw(fb, x + 1, y + 1, text, rgb(3, 48, 64));
    font.draw(fb, x, y, text, color)
}

/// Truncates `text` with an ellipsis to fit `width` in `font`.
fn fit_text(font: &Font, text: &str, width: i32) -> String {
    if font.measure(text) <= width {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        if font.measure(&format!("{out}{ch}...")) > width {
            break;
        }
        out.push(ch);
    }
    format!("{out}...")
}

// ------------------------------------------------------------------- icons
// Original Frutivia pictures, drawn by code: a glass folder, a droplet, a
// leaf, a note, a globe, a gear, a power mark, the demo tray trio. No
// picture is copied from anywhere; these are simple shapes in the flavor's
// aqua/green glass.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Folder,
    Home,
    Documents,
    Pictures,
    Music,
    Downloads,
    Settings,
    Program,
    Network,
    Power,
    Volume,
    Sleep,
    Restart,
    ShutDown,
}

/// An original Frutivia icon at `size`, drawn by code.
pub fn glyph_icon(glyph: Glyph, size: i32) -> Icon {
    let mut fb = Framebuffer::new(size, size, 0);
    let s = size as f32;
    let at = |f: f32| (f * s) as i32;
    let glass = |fb: &mut Framebuffer, r: Rect, top: u32, mid: u32, bottom: u32| {
        glass_panel(fb, r, (size / 8).max(2), top, mid, bottom);
    };
    match glyph {
        Glyph::Folder | Glyph::Home | Glyph::Documents | Glyph::Downloads => {
            // A glass folder: tab, body, shine.
            glass(&mut fb, Rect::new(at(0.06), at(0.22), at(0.44), at(0.16)), rgb(255, 214, 110), rgb(250, 180, 60), rgb(214, 138, 30));
            glass(&mut fb, Rect::new(at(0.06), at(0.32), at(0.88), at(0.56)), rgb(255, 226, 140), rgb(252, 196, 84), rgb(222, 152, 40));
            match glyph {
                Glyph::Home => draw_house(&mut fb, size),
                Glyph::Documents => draw_lines(&mut fb, size),
                Glyph::Downloads => draw_arrow_down(&mut fb, size),
                _ => {}
            }
        }
        Glyph::Pictures => {
            glass(&mut fb, Rect::new(at(0.08), at(0.14), at(0.84), at(0.72)), rgb(190, 240, 255), rgb(110, 205, 240), rgb(40, 140, 200));
            // Sun and hills.
            circle(&mut fb, at(0.68), at(0.34), (size / 9).max(2), rgb(255, 224, 110));
            for x in at(0.12)..at(0.88) {
                let hill = at(0.78) - ((x - at(0.12)) * at(0.30) / at(0.76).max(1));
                fb.vline(x, hill, at(0.82) - hill, rgb(70, 190, 110));
            }
        }
        Glyph::Music => {
            glass(&mut fb, Rect::new(at(0.08), at(0.08), at(0.84), at(0.84)), rgb(210, 250, 230), rgb(120, 225, 190), rgb(30, 170, 140));
            // A note: stem, flag, head.
            fb.fill(Rect::new(at(0.58), at(0.20), (size / 12).max(2), at(0.46)), rgb(6, 84, 92));
            fb.fill(Rect::new(at(0.58), at(0.20), at(0.22), (size / 10).max(2)), rgb(6, 84, 92));
            circle(&mut fb, at(0.48), at(0.70), (size / 6).max(3), rgb(6, 84, 92));
        }
        Glyph::Settings => {
            glass(&mut fb, Rect::new(at(0.08), at(0.08), at(0.84), at(0.84)), rgb(225, 245, 250), rgb(160, 215, 230), rgb(80, 155, 185));
            draw_gear(&mut fb, size, rgb(10, 96, 120));
        }
        Glyph::Program => {
            draw_orb(&mut fb, Rect::new(at(0.06), at(0.06), at(0.88), at(0.88)), false, false);
        }
        Glyph::Network => {
            // Radiating arcs over a dot.
            for (r, color) in [(0.42, rgb(235, 253, 255)), (0.30, rgb(200, 248, 255)), (0.18, rgb(160, 240, 252))] {
                arc(&mut fb, at(0.5), at(0.74), at(r), color, (size / 7).max(2));
            }
            circle(&mut fb, at(0.5), at(0.74), (size / 8).max(2), rgb(255, 255, 255));
        }
        Glyph::Power => {
            // A battery with a green charge.
            glass(&mut fb, Rect::new(at(0.08), at(0.30), at(0.72), at(0.40)), rgb(230, 250, 240), rgb(170, 230, 200), rgb(90, 185, 140));
            fb.fill(Rect::new(at(0.82), at(0.42), at(0.10), at(0.16)), rgb(200, 240, 220));
            fb.fill(Rect::new(at(0.14), at(0.36), at(0.46), at(0.28)), rgb(60, 205, 110));
        }
        Glyph::Volume => {
            // A speaker with two sound arcs.
            for y in at(0.30)..at(0.70) {
                let spread = ((y - at(0.5)).abs() * 2).min(at(0.22));
                fb.hline(at(0.14), y, at(0.16) + at(0.22) - spread, rgb(225, 250, 255));
            }
            arc(&mut fb, at(0.52), at(0.5), at(0.20), rgb(220, 250, 255), (size / 8).max(2));
            arc(&mut fb, at(0.52), at(0.5), at(0.34), rgb(180, 242, 252), (size / 8).max(2));
        }
        Glyph::Sleep => {
            // A crescent moon.
            circle(&mut fb, at(0.46), at(0.5), at(0.34), rgb(255, 230, 140));
            circle(&mut fb, at(0.62), at(0.38), at(0.30), 0);
            // The cut circle painted transparent again.
            for y in 0..size {
                for x in 0..size {
                    let (dx, dy) = (x - at(0.62), y - at(0.38));
                    if dx * dx + dy * dy <= at(0.30) * at(0.30) {
                        fb.set(x, y, 0);
                    }
                }
            }
        }
        Glyph::Restart => {
            arc(&mut fb, at(0.5), at(0.52), at(0.32), rgb(190, 245, 255), (size / 9).max(2));
            // Arrow head at the arc's top right.
            for i in 0..at(0.24) {
                fb.hline(at(0.72) - i / 2, at(0.16) + i, (size / 9).max(2), rgb(190, 245, 255));
            }
        }
        Glyph::ShutDown => {
            arc(&mut fb, at(0.5), at(0.56), at(0.30), rgb(255, 190, 170), (size / 9).max(2));
            fb.fill(Rect::new(at(0.46), at(0.12), (size / 9).max(2), at(0.34)), rgb(255, 170, 150));
        }
    }
    Icon { width: size, height: size, pixels: fb.pixels }
}

fn circle(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, color: u32) {
    for y in (cy - r)..=(cy + r) {
        for x in (cx - r)..=(cx + r) {
            let (dx, dy) = (x - cx, y - cy);
            if dx * dx + dy * dy <= r * r {
                fb.set(x, y, color);
            }
        }
    }
}

/// The upper half of a ring (network/volume arcs, power/restart marks).
fn arc(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, color: u32, thick: i32) {
    for y in (cy - r - thick)..=cy {
        for x in (cx - r - thick)..=(cx + r + thick) {
            let (dx, dy) = (x - cx, y - cy);
            let d2 = dx * dx + dy * dy;
            if d2 <= (r + thick) * (r + thick) && d2 >= (r - thick).max(0) * (r - thick).max(0) {
                fb.set(x, y, color);
            }
        }
    }
}

fn draw_house(fb: &mut Framebuffer, size: i32) {
    let s = size as f32;
    let at = |f: f32| (f * s) as i32;
    let ink = rgb(146, 92, 20);
    for i in 0..at(0.22) {
        fb.hline(at(0.5) - i, at(0.44) + i / 2, i * 2, ink);
    }
    fb.fill(Rect::new(at(0.38), at(0.58), at(0.24), at(0.22)), ink);
}

fn draw_lines(fb: &mut Framebuffer, size: i32) {
    let s = size as f32;
    let at = |f: f32| (f * s) as i32;
    for row in 0..3 {
        fb.fill(Rect::new(at(0.26), at(0.46) + row * at(0.13), at(0.48), (size / 14).max(1)), rgb(146, 92, 20));
    }
}

fn draw_arrow_down(fb: &mut Framebuffer, size: i32) {
    let s = size as f32;
    let at = |f: f32| (f * s) as i32;
    let ink = rgb(20, 110, 90);
    fb.fill(Rect::new(at(0.44), at(0.40), at(0.12), at(0.24)), ink);
    for i in 0..at(0.16) {
        fb.hline(at(0.5) - (at(0.16) - i), at(0.64) + i, (at(0.16) - i) * 2, ink);
    }
}

fn draw_gear(fb: &mut Framebuffer, size: i32, ink: u32) {
    let c = size / 2;
    for tooth in 0..8 {
        let angle = tooth as f32 * std::f32::consts::TAU / 8.0;
        let (tx, ty) = (c + (angle.cos() * size as f32 * 0.34) as i32, c + (angle.sin() * size as f32 * 0.34) as i32);
        circle(fb, tx, ty, (size / 9).max(2), ink);
    }
    circle(fb, c, c, size / 4, ink);
    circle(fb, c, c, size / 8, rgb(225, 245, 250));
}

/// The saturated orb (orb D, "Operadora Saturada"): a glossy aqua-to-green
/// sphere with a hard specular highlight, a droplet and a leaf — drawn by
/// code, the flavor's Start button and mark. `pressed` deepens it and
/// `hover` lights its rim.
pub fn draw_orb(fb: &mut Framebuffer, r: Rect, pressed: bool, hover: bool) {
    let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
    let rad = r.w.min(r.h) / 2 - 1;
    if hover || pressed {
        // The glow the saturated orb throws on the glass around it.
        for y in (cy - rad - 3)..=(cy + rad + 3) {
            for x in (cx - rad - 3)..=(cx + rad + 3) {
                let (dx, dy) = (x - cx, y - cy);
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                if d > rad as f32 && d < rad as f32 + 3.5 {
                    let alpha = ((rad as f32 + 3.5 - d) * 40.0) as u32;
                    let under = fb.get(x, y);
                    fb.set(x, y, mix(rgb(120, 255, 220), under, alpha.min(120)));
                }
            }
        }
    }
    for y in (cy - rad)..=(cy + rad) {
        for x in (cx - rad)..=(cx + rad) {
            let (dx, dy) = (x - cx, y - cy);
            let d2 = dx * dx + dy * dy;
            if d2 > rad * rad {
                continue;
            }
            // Light from the upper left: brightness follows the sphere's
            // normal toward that light, saturated aqua up top to deep
            // green-aqua below.
            let nx = dx as f32 / rad as f32;
            let ny = dy as f32 / rad as f32;
            let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
            let light = (0.55 * -nx + 0.75 * -ny + 0.65 * nz).clamp(0.0, 1.4);
            let deep = if pressed { 0.82 } else { 1.0 };
            let base = mix(rgb(0, 196, 178), rgb(0, 92, 120), ((ny + 1.0) * 127.0) as u32);
            let lit = mix(rgb(190, 255, 240), base, (light * 120.0 * deep) as u32);
            let color = if light > 0.95 {
                mix(rgb(255, 255, 255), lit, ((light - 0.95) * 420.0) as u32)
            } else if light < 0.55 {
                mix(rgb(0, 52, 84), lit, ((0.55 - light) * 220.0) as u32)
            } else {
                lit
            };
            fb.set(x, y, color);
        }
    }
    // Rim light along the bottom edge, the glass signature.
    for x in (cx - rad)..=(cx + rad) {
        let dx = x - cx;
        let dy = ((rad * rad - dx * dx).max(0) as f32).sqrt() as i32;
        if dy > rad / 3 {
            let under = fb.get(x, cy + dy - 1);
            fb.set(x, cy + dy - 1, mix(rgb(170, 255, 235), under, 150));
        }
    }
    // A leaf at the orb's lower right and a droplet upper right: the
    // Frutiger-Aero pair, small and original.
    let leaf = rgb(64, 205, 96);
    for i in 0..(rad / 2).max(3) {
        let w = ((rad / 2 - i) as f32 * 0.7) as i32;
        let under = fb.get(cx + rad / 3, cy + rad / 2 - i);
        fb.hline(cx + rad / 3 + i / 2, cy + rad / 2 - i, w.max(1), mix(leaf, under, 200));
    }
    circle(fb, cx + rad / 2, cy - rad / 2, (rad / 6).max(2), rgb(225, 253, 255));
    circle(fb, cx + rad / 2 - 1, cy - rad / 2 - 1, (rad / 12).max(1), rgb(255, 255, 255));
}

/// The generic program/window picture of the flavor (orb in a glass tile),
/// standing in where a program or window brings no icon of its own — never
/// the generic pack's picture.
pub fn generic_icon(size: i32) -> Icon {
    glyph_icon(Glyph::Program, size)
}

/// The demo tray trio, original pictures (network, power, volume).
pub fn demo_tray() -> Vec<Option<Icon>> {
    vec![
        Some(glyph_icon(Glyph::Network, 16)),
        Some(glyph_icon(Glyph::Power, 16)),
        Some(glyph_icon(Glyph::Volume, 16)),
    ]
}

// --------------------------------------------------------------------- bar

/// Paints the Frutivia bar at 1x from the same `Bar` data the generic
/// flavors paint (tasks, pinned, tray, clock) and returns the layout input
/// hit-tests against, in the same `BarLayout` shape `shell::hit_bar`
/// already routes.
pub fn paint_bar(width: i32, bar: &Bar, regular: &Font, bold: &Font) -> (Framebuffer, BarLayout) {
    let h = BAR_HEIGHT;
    let mut fb = Framebuffer::new(width, h, rgb(6, 92, 112));
    glass_gradient(
        &mut fb,
        Rect::new(0, 0, width, h),
        rgb(120, 225, 235),
        rgb(28, 160, 190),
        rgb(6, 92, 122),
    );
    // Bubbles rising in the glass, fixed places so the bar does not shimmer.
    for (bx, by, br) in [(90, 26, 3), (210, 12, 2), (340, 30, 4), (520, 16, 2), (700, 28, 3), (880, 12, 2), (1040, 26, 3)] {
        if bx < width {
            let under = fb.get(bx, by);
            circle(&mut fb, bx, by, br, mix(rgb(220, 252, 255), under, 70));
        }
    }
    fb.hline(0, 0, width, rgb(235, 253, 255));
    fb.hline(0, h - 1, width, rgb(3, 54, 74));

    let pointer = bar.pointer;
    // The orb: Start.
    let start = Rect::new(4, 2, 44, 36);
    draw_orb(
        &mut fb,
        Rect::new(7, 3, 34, 34),
        bar.start_pressed || (pointer == Some(PointerPart::Start) && bar.pointer_down),
        pointer == Some(PointerPart::Start) || bar.start_pressed,
    );

    // Right side first, so the tasks know their room: show-desktop strip,
    // clock over date, tray icons, hidden-icons arrow.
    let show_desktop = Rect::new(width - 9, 0, 9, h);
    wash(&mut fb, show_desktop, 0, rgb(255, 255, 255), if pointer == Some(PointerPart::ShowDesktop) { 90 } else { 36 });
    let clock_w = regular.measure(&bar.clock).max(regular.measure(&bar.date)).max(regular.measure(&bar.clock_widest)) + 16;
    let clock = Rect::new(show_desktop.x - clock_w, 0, clock_w, h);
    if pointer == Some(PointerPart::Clock) {
        wash(&mut fb, clock.inset(1, 3, 1, 3), 6, rgb(255, 255, 255), 55);
    }
    let cx = clock.x + (clock.w - regular.measure(&bar.clock)) / 2;
    text_shadow(&mut fb, regular, cx, 4, &bar.clock, rgb(255, 255, 255));
    let dx = clock.x + (clock.w - regular.measure(&bar.date)) / 2;
    text_shadow(&mut fb, regular, dx, 21, &bar.date, rgb(205, 245, 250));

    let mut tray_right = clock.x - 4;
    let tray_arrow = if bar.tray_all_shown {
        None
    } else {
        let r = Rect::new(tray_right - 18, 8, 18, 24);
        if pointer == Some(PointerPart::TrayArrow) || bar.tray_box_open {
            wash(&mut fb, r, 5, rgb(255, 255, 255), 70);
        }
        // A small upward chevron, original.
        for i in 0..5 {
            fb.hline(r.x + 4 + i, r.y + 14 - i, 2, rgb(235, 253, 255));
            fb.hline(r.x + r.w - 6 - i, r.y + 14 - i, 2, rgb(235, 253, 255));
        }
        tray_right = r.x - 2;
        Some(r)
    };
    let tray_w = bar.tray.len() as i32 * 22;
    let tray_x = tray_right - tray_w;
    let well = Rect::new(tray_x - 4, 4, tray_w + 8 + clock_w + 9, h - 8);
    let mut tray_rects = Vec::new();
    for (i, icon) in bar.tray.iter().enumerate() {
        let slot = Rect::new(tray_x + i as i32 * 22, 8, 22, 24);
        if pointer == Some(PointerPart::TrayIcon(i)) {
            wash(&mut fb, slot, 5, rgb(255, 255, 255), 70);
        }
        if let Some(icon) = icon {
            draw_icon_fitted(&mut fb, icon, Rect::new(slot.x + 3, slot.y + 4, 16, 16));
        }
        tray_rects.push(Rect::new(slot.x + 3, slot.y + 4, 16, 16));
    }

    // Pinned programs: glass tiles with the program's real icon; a running
    // one carries its task's state and an underline of light.
    let mut x = start.right() + 4;
    let mut pinned_rects = Vec::new();
    let mut task_rects: Vec<Rect> = vec![Rect::default(); bar.tasks.len()];
    for (i, pinned) in bar.pinned.iter().enumerate() {
        let slot = Rect::new(x, 3, 42, 34);
        let running = pinned.task.and_then(|t| bar.tasks.get(t));
        let active = running.is_some_and(|t| t.state == TaskState::Active);
        if active || pointer == Some(PointerPart::Pinned(i)) {
            glass_panel(
                &mut fb,
                slot,
                7,
                rgb(190, 248, 252),
                rgb(90, 205, 228),
                rgb(24, 140, 180),
            );
            if !active {
                wash(&mut fb, slot, 7, rgb(255, 255, 255), 40);
            }
        }
        if let Some(icon) = &pinned.icon {
            draw_icon_fitted(&mut fb, icon, Rect::new(slot.x + 5, slot.y + 1, 32, 32));
        }
        if running.is_some() {
            fb.fill(Rect::new(slot.x + 8, slot.bottom() - 3, slot.w - 16, 2), rgb(190, 255, 240));
        }
        if let Some(t) = pinned.task {
            if t < task_rects.len() {
                task_rects[t] = slot;
            }
        }
        pinned_rects.push(slot);
        x = slot.right() + 3;
    }

    // Task buttons for the windows not standing in a pinned slot: glass
    // pills, active one bright and bold, flashing one warm.
    let loose: Vec<usize> = (0..bar.tasks.len()).filter(|&t| task_rects[t].w == 0).collect();
    let room = (well.x - 6 - x).max(0);
    let each = if loose.is_empty() {
        0
    } else {
        (room / loose.len() as i32).clamp(48, 168)
    };
    for &t in &loose {
        let task = &bar.tasks[t];
        let slot = Rect::new(x, 5, (each - 4).max(40), 30);
        let (top, mid, bottom) = match task.state {
            TaskState::Active => (rgb(205, 250, 252), rgb(105, 215, 235), rgb(30, 150, 195)),
            TaskState::Flashing => (rgb(255, 236, 190), rgb(255, 200, 110), rgb(235, 150, 60)),
            TaskState::Normal => (rgb(150, 225, 240), rgb(60, 175, 210), rgb(16, 118, 160)),
        };
        glass_panel(&mut fb, slot, 8, top, mid, bottom);
        if pointer == Some(PointerPart::Task(t)) && task.state != TaskState::Active {
            wash(&mut fb, slot, 8, rgb(255, 255, 255), 55);
        }
        if let Some(icon) = &task.icon {
            draw_icon_fitted(&mut fb, icon, Rect::new(slot.x + 6, slot.y + 7, 16, 16));
        }
        let font = if task.state == TaskState::Active { bold } else { regular };
        let title = fit_text(font, &task.title, slot.w - 32);
        text_shadow(&mut fb, font, slot.x + 27, slot.y + 8, &title, rgb(255, 255, 255));
        task_rects[t] = slot;
        x += each;
    }

    let layout = BarLayout {
        start,
        tasks: task_rects,
        first_task: 0,
        scroll: None,
        well,
        tray: tray_rects,
        clock,
        number: None,
        quick: None,
        task_band: None,
        pinned: pinned_rects,
        show_desktop: Some(show_desktop),
        tray_arrow,
        task_pages: Vec::new(),
        language: None,
        aero: true,
    };
    (fb, layout)
}

// -------------------------------------------------------------------- menu

const MENU_W: i32 = 468;
const LEFT_W: i32 = 264;
const HEADER_H: i32 = 48;
const ROW_H: i32 = 36;
const PLACE_H: i32 = 28;
const SEARCH_H: i32 = 40;
const POWER_H: i32 = 40;
const PINNED_MAX: usize = 6;

/// One laid-out Frutivia menu: entries, actions and rects in the same
/// shapes the generic menus return, so hover, arrows, cascade and choosing
/// route through the existing code unchanged.
pub struct FrutiviaMenu {
    pub menu: Menu,
    pub layout: MenuLayout,
    pub actions: Vec<MenuAction>,
    /// How many pinned program rows stand in the left column.
    pub pinned_rows: usize,
}

/// Lays out the two-column menu for `apps` in `room` 1x pixels above the
/// bar. Left: pinned programs (the first real ones, until pinning is a
/// setting), All Programs, search. Right: places, Settings, Hide bar. Bottom:
/// the signature and the power buttons (real session actions via crate::actions, confirmation before restart/shutdown).
pub fn menu_layout(apps: &[DesktopApp], room: i32, lang: Lang) -> FrutiviaMenu {
    let labels = labels(lang);
    let user = demo::user_name();
    // Pinned rows give way on a short screen so places and power always fit.
    let body_room = (room - HEADER_H - POWER_H - 14).max(ROW_H + SEARCH_H);
    let pinned_fit = ((body_room - ROW_H - SEARCH_H) / ROW_H).clamp(1, PINNED_MAX as i32) as usize;
    let pinned_rows = apps.len().min(pinned_fit);
    let left_h = pinned_rows as i32 * ROW_H + ROW_H + SEARCH_H;
    let right_rows = 5 + 2; // places + Settings/Hide bar
    let right_h = right_rows * PLACE_H + 10;
    let body_h = left_h.max(right_h);
    let height = HEADER_H + body_h + POWER_H + 14;
    let mut entries = Vec::new();
    let mut actions = Vec::new();
    let mut rects = Vec::new();
    let left_x = 10;
    let right_x = left_x + LEFT_W + 12;
    let right_w = MENU_W - right_x - 10;
    let mut y = HEADER_H + 6;
    for (i, app) in apps.iter().take(pinned_rows).enumerate() {
        entries.push(MenuEntry::item(&escape_access_keys(&app.name), program_picture(app, 32)));
        actions.push(MenuAction::Launch(i));
        rects.push(Rect::new(left_x, y, LEFT_W, ROW_H));
        y += ROW_H;
    }
    entries.push(MenuEntry::submenu(labels.all_programs, Some(glyph_icon(Glyph::Folder, 32))));
    actions.push(MenuAction::Programs);
    rects.push(Rect::new(left_x, y, LEFT_W, ROW_H));
    let places = [
        (labels.home, Glyph::Home),
        (labels.documents, Glyph::Documents),
        (labels.pictures, Glyph::Pictures),
        (labels.music, Glyph::Music),
        (labels.downloads, Glyph::Downloads),
        (labels.settings, Glyph::Settings),
        (labels.hide_bar, Glyph::Settings),
    ];
    let mut ry = HEADER_H + 6;
    for (label, glyph) in places {
        entries.push(MenuEntry::item(label, Some(glyph_icon(glyph, 24))));
        actions.push(if label == labels.hide_bar {
            MenuAction::ToggleBar
        } else {
            MenuAction::Fixed(label.to_string())
        });
        rects.push(Rect::new(right_x, ry, right_w, PLACE_H));
        ry += PLACE_H;
        if label == labels.downloads {
            ry += 10;
        }
    }
    let _ = user;
    let power_y = height - POWER_H - 8;
    let power = [(labels.sleep, Glyph::Sleep), (labels.restart, Glyph::Restart), (labels.shut_down, Glyph::ShutDown)];
    let power_w = (MENU_W - 20 - 16) / 3;
    for (i, (label, glyph)) in power.iter().enumerate() {
        entries.push(MenuEntry::item(label, Some(glyph_icon(*glyph, 20))));
        actions.push(MenuAction::Fixed(label.to_string()));
        rects.push(Rect::new(10 + i as i32 * (power_w + 8), power_y, power_w, POWER_H - 6));
    }
    let layout = MenuLayout {
        width: MENU_W,
        height,
        rects,
        shortcut_x: 0,
        frame: 0,
        columns: vec![(left_x, LEFT_W), (right_x, right_w)],
        lines: vec![left_x + LEFT_W + 5],
        scroll: None,
    };
    FrutiviaMenu { menu: Menu::new(entries), layout, actions, pinned_rows }
}

/// A real program's picture: its own theme icon, else the flavor's orb tile.
fn program_picture(app: &DesktopApp, size: i32) -> Option<Icon> {
    icons::program_icon(app.icon.as_deref(), size, true).or_else(|| Some(generic_icon(size)))
}

/// Paints the two-column menu and returns it as a `MenuRender`, enlarged by
/// `scale_factor` like every menu here.
pub fn render_menu(apps: &[DesktopApp], room: i32, hover: Option<usize>, scale_factor: i32, regular: &Font, bold: &Font) -> MenuRender {
    let lang = lang();
    let labels = labels(lang);
    let laid = menu_layout(apps, room, lang);
    let (w, h) = (laid.layout.width, laid.layout.height);
    let mut fb = Framebuffer::new(w, h, rgb(8, 96, 122));
    glass_panel(&mut fb, Rect::new(0, 0, w, h), 12, rgb(140, 232, 242), rgb(40, 172, 202), rgb(8, 96, 130));
    // Aurora wash: green light drifting in from the top right.
    for y in 0..h / 2 {
        for x in w / 2..w {
            let d = ((x - w) as f32).hypot(y as f32) / w as f32;
            let alpha = ((0.75 - d).max(0.0) * 90.0) as u32;
            if alpha > 0 {
                let under = fb.get(x, y);
                fb.set(x, y, mix(rgb(120, 255, 190), under, alpha));
            }
        }
    }
    // Header: orb, user, signature.
    draw_orb(&mut fb, Rect::new(12, 7, 38, 38), false, false);
    let user = demo::user_name();
    text_shadow(&mut fb, bold, 58, 10, &user, rgb(255, 255, 255));
    text_shadow(&mut fb, regular, 58, 28, SIGNATURE, rgb(205, 248, 252));
    let title = "Bevel Frutivia";
    text_shadow(&mut fb, bold, w - 14 - bold.measure(title), 10, title, rgb(255, 255, 255));
    // Left column: frosted white glass.
    let left_panel = Rect::new(6, HEADER_H + 2, LEFT_W + 8, h - HEADER_H - POWER_H - 16);
    glass_panel(&mut fb, left_panel, 9, rgb(248, 254, 255), rgb(226, 246, 250), rgb(196, 232, 242));
    // Entries.
    for (i, entry) in laid.menu.entries.iter().enumerate() {
        let r = laid.layout.rects[i];
        let in_left = r.x < LEFT_W;
        let is_power = i >= laid.menu.entries.len() - 3;
        if hover == Some(i) {
            if in_left {
                glass_panel(&mut fb, r.inset(2, 2, 2, 2), 7, rgb(170, 242, 250), rgb(80, 205, 232), rgb(28, 150, 200));
            } else {
                wash(&mut fb, r.inset(1, 1, 1, 1), 7, rgb(255, 255, 255), 85);
            }
        }
        if is_power {
            glass_panel(&mut fb, r, 8, rgb(150, 228, 242), rgb(60, 178, 212), rgb(18, 122, 165));
            if hover == Some(i) {
                wash(&mut fb, r, 8, rgb(255, 255, 255), 60);
            }
        }
        let label = crate::shell::clean_label(&entry.label);
        let icon_box = if in_left {
            Rect::new(r.x + 6, r.y + 2, 32, 32)
        } else if is_power {
            Rect::new(r.x + 8, r.y + (r.h - 20) / 2, 20, 20)
        } else {
            Rect::new(r.x + 5, r.y + 3, 24, 24)
        };
        if let Some(icon) = &entry.icon {
            draw_icon_fitted(&mut fb, icon, icon_box);
        }
        let text_x = icon_box.right() + 7;
        let font = if in_left && i < laid.pinned_rows { bold } else { regular };
        let shown = fit_text(font, &label, r.right() - text_x - 18);
        let color = if in_left && hover != Some(i) { rgb(8, 62, 84) } else { rgb(255, 255, 255) };
        if in_left && hover != Some(i) {
            font.draw(&mut fb, text_x, r.y + (r.h - font.height) / 2 + 2, &shown, color);
        } else {
            text_shadow(&mut fb, font, text_x, r.y + (r.h - font.height) / 2 + 2, &shown, color);
        }
        if entry.kind == bevel_core::paint::EntryKind::Submenu {
            // The cascade arrow, original chevron.
            let (ax, ay) = (r.right() - 16, r.y + r.h / 2);
            for k in 0..6 {
                fb.hline(ax + k, ay - 5 + k, 2, color);
                fb.hline(ax + k, ay + 5 - k, 2, color);
            }
        }
    }
    // Search box under the left column (decorative for now; typing to
    // filter is a later step, and the README says so).
    let search_y = HEADER_H + 6 + (laid.pinned_rows as i32 + 1) * ROW_H + 4;
    let search = Rect::new(12, search_y, LEFT_W - 4, 30);
    if search.bottom() < h - POWER_H - 12 {
        wash(&mut fb, search, 8, rgb(255, 255, 255), 235);
        wash(&mut fb, search.inset(0, 0, 0, search.h / 2), 8, rgb(255, 255, 255), 120);
        circle(&mut fb, search.x + 14, search.y + 13, 5, rgb(120, 190, 210));
        circle(&mut fb, search.x + 14, search.y + 13, 3, rgb(248, 254, 255));
        fb.fill(Rect::new(search.x + 17, search.y + 17, 6, 3), rgb(120, 190, 210));
        let hint = fit_text(regular, labels.search, search.w - 40);
        regular.draw(&mut fb, search.x + 28, search.y + 8, &hint, rgb(96, 140, 155));
    }
    // With few programs pinned, the left column's spare glass carries a
    // faint orb watermark and the signature instead of standing empty.
    let spare_top = search_y + 38;
    let spare_bottom = h - POWER_H - 18;
    if spare_bottom - spare_top > 56 {
        let side = (spare_bottom - spare_top - 8).min(92);
        let mut ghost = Framebuffer::new(side, side, 0);
        draw_orb(&mut ghost, Rect::new(0, 0, side, side), false, false);
        for y in 0..side {
            for x in 0..side {
                let src = ghost.get(x, y);
                if src >> 24 > 0 {
                    let (px, py) = (left_panel.x + (left_panel.w - side) / 2 + x, spare_top + y);
                    let under = fb.get(px, py);
                    fb.set(px, py, mix(src | 0xFF00_0000, under, 46));
                }
            }
        }
        let sig_x = left_panel.x + (left_panel.w - regular.measure(SIGNATURE)) / 2;
        regular.draw(&mut fb, sig_x, spare_bottom - 16, SIGNATURE, rgb(70, 140, 160));
    }
    let mut menu = laid.menu;
    menu.hover = hover;
    let fb = if scale_factor > 1 { scale::upscale(&fb, scale_factor) } else { fb };
    MenuRender { menu, style: MenuStyle::SevenStart, layout: laid.layout, fb, actions: laid.actions }
}

/// The All Programs cascade in the flavor's glass: every real program,
/// one column, placed beside the entry that opened it.
pub fn render_cascade(
    apps: &[DesktopApp],
    screen: Rect,
    parent: Rect,
    entry: Rect,
    hover: Option<usize>,
    scale_factor: i32,
    regular: &Font,
    bold: &Font,
) -> (MenuRender, i32, i32) {
    let labels = labels(lang());
    const MAX: usize = 60;
    const ROW: i32 = 28;
    let shown = apps.len().min(MAX);
    let extra = usize::from(apps.len() > MAX) + usize::from(apps.is_empty());
    let rows = (shown + extra).max(1) as i32;
    let w = 284;
    let h = (rows * ROW + 16).min((screen.h - 8).max(ROW + 16));
    let mut entries = Vec::new();
    let mut actions = Vec::new();
    let mut rects = Vec::new();
    for (i, app) in apps.iter().take(MAX).enumerate() {
        entries.push(MenuEntry::item(&escape_access_keys(&app.name), program_picture(app, 20)));
        actions.push(MenuAction::Launch(i));
        rects.push(Rect::new(8, 8 + i as i32 * ROW, w - 16, ROW));
    }
    if apps.len() > MAX {
        let mut more = MenuEntry::item(&format!("(+{} {})", apps.len() - MAX, labels.more), None);
        more.disabled = true;
        entries.push(more);
        actions.push(MenuAction::None);
        rects.push(Rect::new(8, 8 + shown as i32 * ROW, w - 16, ROW));
    }
    if apps.is_empty() {
        let mut empty = MenuEntry::item(labels.empty, None);
        empty.disabled = true;
        entries.push(empty);
        actions.push(MenuAction::None);
        rects.push(Rect::new(8, 8, w - 16, ROW));
    }
    let layout = MenuLayout {
        width: w,
        height: h,
        rects,
        shortcut_x: 0,
        frame: 0,
        columns: vec![(8, w - 16)],
        lines: Vec::new(),
        scroll: None,
    };
    let mut fb = Framebuffer::new(w, h, rgb(10, 104, 132));
    glass_panel(&mut fb, Rect::new(0, 0, w, h), 10, rgb(160, 238, 248), rgb(52, 182, 212), rgb(10, 104, 140));
    for (i, entry) in entries.iter().enumerate() {
        let r = layout.rects[i];
        if r.bottom() > h - 4 {
            break;
        }
        if hover == Some(i) {
            glass_panel(&mut fb, r.inset(1, 1, 1, 1), 6, rgb(205, 250, 252), rgb(110, 218, 238), rgb(36, 156, 205));
        }
        if let Some(icon) = &entry.icon {
            draw_icon_fitted(&mut fb, icon, Rect::new(r.x + 4, r.y + 4, 20, 20));
        }
        let label = crate::shell::clean_label(&entry.label);
        let shown_text = fit_text(regular, &label, r.w - 40);
        let color = if entry.disabled { rgb(170, 220, 232) } else { rgb(255, 255, 255) };
        text_shadow(&mut fb, regular, r.x + 31, r.y + 7, &shown_text, color);
    }
    let _ = bold;
    let mut menu = Menu::new(entries);
    menu.hover = hover;
    let fb = if scale_factor > 1 { scale::upscale(&fb, scale_factor) } else { fb };
    // Beside the entry that opened it (the left column's All Programs),
    // over the menu's right column as submenus stand, flipping left when
    // the screen runs out; bottom aligned with the entry when that fits.
    let _ = parent;
    let mut x = entry.right() - 6 * scale_factor;
    if x + fb.width > screen.right() {
        x = (entry.x - fb.width + 6 * scale_factor).max(screen.x);
    }
    let mut y = entry.bottom() - fb.height;
    if y < screen.y {
        y = screen.y;
    }
    if y + fb.height > screen.bottom() {
        y = (screen.bottom() - fb.height).max(screen.y);
    }
    (MenuRender { menu, style: MenuStyle::SevenStart, layout, fb, actions }, x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> DesktopApp {
        DesktopApp {
            id: format!("{name}.desktop"),
            name: name.into(),
            exec: name.to_lowercase(),
            icon: None,
            terminal: false,
            categories: Vec::new(),
            path: std::path::PathBuf::from(format!("/usr/share/applications/{name}.desktop")),
        }
    }

    #[test]
    fn menu_is_two_columns_with_places_and_power() {
        let apps: Vec<DesktopApp> = (0..8).map(|i| app(&format!("App{i}"))).collect();
        let laid = menu_layout(&apps, 640, Lang::En);
        assert_eq!(laid.pinned_rows, PINNED_MAX);
        assert_eq!(laid.layout.columns.len(), 2);
        // Left column entries end before the right column starts.
        let (left_x, left_w) = laid.layout.columns[0];
        let (right_x, _) = laid.layout.columns[1];
        assert!(left_x + left_w < right_x);
        for (i, r) in laid.layout.rects.iter().enumerate() {
            assert!(r.right() <= laid.layout.width, "entry {i} inside the menu");
            assert!(r.bottom() <= laid.layout.height, "entry {i} inside the menu");
        }
        // All Programs is the cascade door, right after the pinned rows.
        assert_eq!(laid.actions[PINNED_MAX], MenuAction::Programs);
        // Power entries are last and only ever log (Fixed, never Launch).
        for action in &laid.actions[laid.actions.len() - 3..] {
            assert!(matches!(action, MenuAction::Fixed(_)));
        }
        // Every entry is selectable except none: arrows walk the whole menu.
        for i in 0..laid.menu.entries.len() {
            assert!(laid.menu.selectable(i, MenuStyle::SevenStart), "entry {i}");
        }
    }

    #[test]
    fn orb_hit_is_the_start_button() {
        let bar = Bar { clock: "4:46 PM".into(), date: "12/16/2026".into(), ..Bar::default() };
        let (font, bold) = letters();
        let (_, layout) = paint_bar(640, &bar, &font, &bold);
        assert_eq!(crate::shell::hit_bar(&layout, 24, 20), crate::shell::BarHit::Start);
        assert_eq!(crate::shell::hit_bar(&layout, 320, 20), crate::shell::BarHit::Empty);
        assert_eq!(crate::shell::hit_bar(&layout, 636, 20), crate::shell::BarHit::ShowDesktop);
    }

    #[test]
    fn portuguese_is_complete_and_shared_languages_fall_back_honestly() {
        let pt = labels(Lang::Pt);
        assert_eq!(pt.all_programs, "Todos os programas");
        assert_eq!(pt.shut_down, "Desligar");
        // No invented words in Athrio's languages yet: English stands.
        for lang in [Lang::Panromana, Lang::Pangermanika, Lang::Pansinika] {
            assert_eq!(labels(lang).all_programs, "All Programs");
        }
        assert_eq!(Lang::parse("pt_BR.UTF-8"), Some(Lang::Pt));
        assert_eq!(Lang::parse("pansinika"), Some(Lang::Pansinika));
        assert_eq!(Lang::parse("tongmun"), Some(Lang::Pansinika));
        assert_eq!(Lang::parse("xx"), None);
    }

    #[test]
    fn ocean_click_is_quiet_soft_and_short() {
        let wav = ocean_click_wav();
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        let samples: Vec<i16> = wav[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        let seconds = samples.len() as f32 / 44_100.0;
        assert!((0.2..0.35).contains(&seconds), "{seconds}s");
        let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap() as f32 / i16::MAX as f32;
        assert!(peak < 0.35, "peak {peak} must stay quiet");
        assert!(peak > 0.05, "peak {peak} must still be audible");
        // No click transient: the first samples start near silence.
        assert!(samples[..64].iter().all(|s| s.unsigned_abs() < 400));
    }

    #[test]
    fn bar_paints_without_the_generic_art() {
        // No install_art() call: the flavor's painting must stand alone.
        let mut bar = Bar {
            clock: "4:46 PM".into(),
            date: "12/16/2026".into(),
            tray: demo_tray(),
            ..Bar::default()
        };
        bar.tasks.push(bevel_core::paint::Task {
            title: "Files".into(),
            icon: Some(generic_icon(16)),
            state: TaskState::Active,
        });
        let (font, bold) = letters();
        let (fb, layout) = paint_bar(1280, &bar, &font, &bold);
        assert_eq!((fb.width, fb.height), (1280, BAR_HEIGHT));
        assert_eq!(layout.tray.len(), 3);
        // The orb is saturated aqua-green, not a gray classic button.
        let orb = fb.get(24, 20);
        assert!((orb >> 8) & 0xFF > 120, "orb green channel: {orb:08x}");
    }
}
