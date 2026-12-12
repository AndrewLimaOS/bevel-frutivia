//! Windows 95's, 98's and 2000's own pictures, sounds and logos that Bevel95 shows, and the letters
//! of the screen fonts its programs draw with (`fonts/`: drawn by Windows 11's own copies of those
//! fonts), in one place (they are Microsoft's, not covered by Bevel95's licence: README.md,
//! "License").
//!
//! Data and nothing else: no drawing, no rules, no dependencies. The one way in is [`get`] (and
//! [`seven_theme`]'s tables of Windows 7's numbers): a picture looked up by what it is, for which
//! look and at which color depth. What a picture is called is "group/name" (`"start/programs"`);
//! the look is the Windows it was taken from (the core decides where else it shows it: Windows
//! 98's Windows Update entry shows 2000's picture, for one). Where the same picture served all
//! three Windows, it answers for each.
//!
//! `get` is a `const fn`: `bevel-core` looks its pictures up while it is compiled, so a name that
//! is not here stops the build, and the programs are built with the pictures inside them, as
//! before.
#![no_std]
#![forbid(unsafe_code)]

mod assets;
mod banner;
mod appwiz;
mod appwiz2000;
mod calculator;
mod colors16;
mod colors256;
mod controls;
mod desktop;
mod display;
mod explorer;
mod file_icons;
mod folder;
mod html_help;
mod icon_pack;
mod internet;
mod mail;
mod notepad;
mod paint;
mod paint_cursors;
mod pointers;
mod quick_launch;
mod seven;
pub mod seven_theme;
mod start;
mod system_pointers;
mod taskbar;
mod tray;
mod vista;
mod web;
mod win31;
mod winhelp;
mod xp;
mod xp_kinds;
mod xp_window;

/// The Windows a picture was taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Win95,
    Win98,
    Win2000,
    /// Windows XP's taskbar and Start menu only (Bevel95's XP bar style, brief 112): a first pass
    /// from published screenshots (`xp.rs`).
    WinXp,
    /// Windows 7 with the Windows 7 Basic theme (its taskbar and Start menu only; a first pass
    /// from published screenshots, `seven.rs`).
    Win7,
    /// Windows Vista with the Windows Vista Basic theme (its taskbar and Start menu only; from the
    /// Reference PC made from the person's own disc, `vista.rs`).
    Vista,
    /// Windows 3.1 (2026-12-10): its own pictures from the 3.1 Reference PC made from the person's
    /// own disks (`win31.rs`), all of them 16-color drawings.
    Win31,
}

/// The screen it was taken from: True Color, or that Windows on a 16-color or 256-color screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Depth {
    TrueColor,
    Sixteen,
    TwoFiftySix,
}

/// The three Windows, for a picture each of them had alike.
pub const EVERY_LOOK: &[Look] = &[Look::Win95, Look::Win98, Look::Win2000];

/// A picture written as text: rows top to bottom, one character per pixel. Where it has a
/// palette, a character is a color in it (0xRRGGBB) and any other is see-through; where it has
/// none, the core says what each character is (an outline, a shadow, ink).
#[derive(Debug)]
pub struct Rows {
    pub w: i32,
    pub h: i32,
    pub palette: &'static [(u8, u32)],
    pub rows: &'static [&'static str],
}

/// A caption cut as pixels: where its ink starts (x, y) and its rows ("#" ink).
pub type Caption = (i32, i32, &'static [&'static str]);

/// Where one picture lies in a sheet of pictures: its name, its first byte, width, height.
pub type Place = (&'static str, usize, i32, i32);

/// What a lookup finds.
#[derive(Clone, Copy, Debug)]
pub enum Art {
    /// A picture written as text.
    Rows(&'static Rows),
    /// A file's bytes, as cut (the core knows each file's layout: raw RGB, RGBA, palette indexes,
    /// bit planes, sound samples, a font's glyphs).
    Bytes(&'static [u8]),
    /// A file of text.
    Text(&'static str),
    /// Colors, 0xRRGGBB: a picture's palette, or a picture's one color.
    Colors(&'static [u32]),
    /// Captions cut as pixels.
    Captions(&'static [Caption]),
    /// The places of the pictures in a sheet.
    Places(&'static [Place]),
}

/// One picture: what it is, the Windows it answers for, its depth.
#[derive(Debug)]
pub struct Entry {
    pub what: &'static str,
    pub looks: &'static [Look],
    pub depth: Depth,
    pub art: Art,
}

/// Every group of pictures.
const GROUPS: &[&[Entry]] = &[
    assets::ENTRIES,
    start::ENTRIES,
    banner::ENTRIES,
    desktop::ENTRIES,
    display::ENTRIES,
    taskbar::ENTRIES,
    appwiz::ENTRIES,
    appwiz2000::ENTRIES,
    quick_launch::ENTRIES,
    tray::ENTRIES,
    folder::ENTRIES,
    explorer::ENTRIES,
    web::ENTRIES,
    internet::ENTRIES,
    file_icons::ENTRIES,
    controls::ENTRIES,
    pointers::ENTRIES,
    system_pointers::ENTRIES,
    html_help::ENTRIES,
    icon_pack::ENTRIES,
    winhelp::ENTRIES,
    calculator::ENTRIES,
    mail::ENTRIES,
    notepad::ENTRIES,
    paint::ENTRIES,
    paint_cursors::ENTRIES,
    colors16::ENTRIES,
    colors256::ENTRIES,
    xp::ENTRIES,
    xp_kinds::ENTRIES,
    xp_window::ENTRIES,
    seven::ENTRIES,
    vista::ENTRIES,
    win31::ENTRIES,
];

/// The picture `what` of `look` at `depth`, if there is one.
pub const fn get(what: &str, look: Look, depth: Depth) -> Option<Art> {
    let mut g = 0;
    while g < GROUPS.len() {
        let group = GROUPS[g];
        let mut i = 0;
        while i < group.len() {
            let e = &group[i];
            if e.depth as u8 == depth as u8 && same(e.what, what) && answers(e.looks, look) {
                return Some(e.art);
            }
            i += 1;
        }
        g += 1;
    }
    None
}

/// Every picture, for listing them (the inventory's counts, tests).
pub fn entries() -> impl Iterator<Item = &'static Entry> {
    GROUPS.iter().flat_map(|g| g.iter())
}

/// The pictures kept in Bevel95's shared art file, `bevel95.dat` beside `bevel95.exe`, instead of
/// inside every program (decisions.md, "The shared art file"): every file (`Art::Bytes`) whose
/// name starts with one of these, except those of `IN_EVERY_PROGRAM`. Chosen by measurement
/// (2026-12-02, `private/probes/artfile`): what all or several programs carried alike.
pub const IN_FILE: &[&str] = &[
    // The XP and 7 styles: the classic looks need none of it.
    "xp/",
    "xp4/",
    "seven/",
    "vista/",
    // The letters of every face and size but the classic looks' own (`IN_EVERY_PROGRAM`).
    "letters/",
    // The classic wallpapers (the classic desktop and Paint's Set As Wallpaper).
    "wallpaper/",
    // The sheets the bar, the folder windows and the browser share.
    "file-icons/sheet",
    "explorer/sheet",
    "web/sheet",
    // Windows 2000's About banner (the games', the Calculator's, Notepad's and Paint's About).
    "about/banner",
];

/// What stays inside every program although `IN_FILE` names its group: what Bevel95's windows
/// need when the art file is not there (Setup's windows before anything is installed, its
/// messages): the letters of the three classic looks.
pub const IN_EVERY_PROGRAM: &[&str] =
    &["letters/ms-sans-serif-11px", "letters/ms-sans-serif-11px-bold", "letters/tahoma-11px", "letters/tahoma-11px-bold"];

/// Whether the file `what` is kept in the art file (`IN_FILE`) rather than in the programs.
pub const fn in_file(what: &str) -> bool {
    let mut i = 0;
    while i < IN_EVERY_PROGRAM.len() {
        if same(IN_EVERY_PROGRAM[i], what) {
            return false;
        }
        i += 1;
    }
    let mut i = 0;
    while i < IN_FILE.len() {
        if starts_with(what, IN_FILE[i]) {
            return true;
        }
        i += 1;
    }
    false
}

/// Whether the entry `e` is one of the art file's.
const fn kept_in_file(e: &Entry) -> bool {
    matches!(e.art, Art::Bytes(_)) && in_file(e.what)
}

/// How many pictures there are in all.
const TOTAL: usize = {
    let mut n = 0;
    let mut g = 0;
    while g < GROUPS.len() {
        n += GROUPS[g].len();
        g += 1;
    }
    n
};

/// Not one of the art file's pictures (`PLACES`).
const NOT_IN_FILE: u16 = u16::MAX;

/// For every picture in `entries`' order, its place among the art file's pictures, or
/// `NOT_IN_FILE`: worked out once, so that each lookup (`file_place`) costs no more than `get`.
const PLACES: [u16; TOTAL] = {
    let mut out = [NOT_IN_FILE; TOTAL];
    let (mut k, mut n) = (0, 0);
    let mut g = 0;
    while g < GROUPS.len() {
        let group = GROUPS[g];
        let mut i = 0;
        while i < group.len() {
            if kept_in_file(&group[i]) {
                out[k] = n;
                n += 1;
            }
            k += 1;
            i += 1;
        }
        g += 1;
    }
    out
};

/// The place of the picture `what` of `look` at `depth` among the art file's pictures
/// (`file_entries`' order), and its length; `None` when it is not one of them.
pub const fn file_place(what: &str, look: Look, depth: Depth) -> Option<(usize, usize)> {
    let mut k = 0;
    let mut g = 0;
    while g < GROUPS.len() {
        let group = GROUPS[g];
        let mut i = 0;
        while i < group.len() {
            let e = &group[i];
            if e.depth as u8 == depth as u8 && same(e.what, what) && answers(e.looks, look) {
                return match e.art {
                    Art::Bytes(b) if PLACES[k] != NOT_IN_FILE => Some((PLACES[k] as usize, b.len())),
                    _ => None,
                };
            }
            k += 1;
            i += 1;
        }
        g += 1;
    }
    None
}

/// The art file's pictures, in the order the file holds them (`file_place`).
pub fn file_entries() -> impl Iterator<Item = &'static Entry> {
    entries().filter(|e| kept_in_file(e))
}

const fn starts_with(a: &str, prefix: &str) -> bool {
    let (a, p) = (a.as_bytes(), prefix.as_bytes());
    if a.len() < p.len() {
        return false;
    }
    let mut i = 0;
    while i < p.len() {
        if a[i] != p[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn answers(looks: &[Look], look: Look) -> bool {
    let mut i = 0;
    while i < looks.len() {
        if looks[i] as u8 == look as u8 {
            return true;
        }
        i += 1;
    }
    false
}
