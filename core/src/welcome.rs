//! The first-launch welcome (the owner's design, 2026-12-04): the first-run questions left the
//! installer ("choosing a look during install can feel a little bit like they are choosing what
//! look to install"); now the bar starts at once in the default look (Windows 98, the classic bar
//! style, the classic desktop on) and over it shows this window, kept above the others but not
//! modal for the PC, in the bar's own look ("we could have the settings window and the whole bar
//! up as well. That way they could see it change as they change the radio selection immediately").
//!
//! A click on a look, a size or the classic desktop is carried out at once by the bar through the
//! very messages its menus send (`Change`: the Theme menu's entry, the Size menu's entry, the
//! Bevel95 menu's desktop command); the window follows the bar (`Welcome::follow`), so it always
//! shows what the bar shows. Nothing is saved before OK: the bar holds every save of settings.txt
//! in memory meanwhile, and OK writes the file once (`settings_text`: exactly the lines Setup's
//! questions page wrote, with the size the person chose). The title's X and Esc do what OK does
//! (nobody gets stuck: the installer's old rule). The owner's own way to see it again
//! (`Welcome::trial`, `bevel95.exe --welcome`) starts from the settings in force, and there X
//! and Esc put everything back and save nothing.
//!
//! When it shows (`wanted`): the bar finds no settings.txt of its own (a fresh install), or one with
//! the line `welcome = show` (a fresh portable copy: the zip's settings.txt carries that line under
//! its first line, Bevel95's mark, so the copy still counts as portable). PROVISIONAL: the window's
//! words and layout (no Windows had it).

use crate::config::{self, WindowsKey};
use crate::dialog::{self, TitleButtons};
use crate::fb::{Framebuffer, Rect};
use crate::kit::{self, Effect, Key, Mods, Press};
use crate::properties;
use crate::scale::Scale;
use crate::setup::{check_rect, has_key, option_rect, paint_check_in, paint_option};
use crate::text::{Font, Fonts};
use crate::theme::{BarStyle, Era, Theme};

/// The answers, with the owner's defaults (the questions Setup's second page asked until
/// 2026-12-04, kept so that OK writes the same lines).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answers {
    /// The classic look (`era` in settings.txt). Under XP or 7 it stays what it was, as the Theme
    /// menu leaves it: XP and 7 run over the 2000 look whatever it says.
    pub era: Era,
    /// The bar style (`bar_style`): Classic, or Windows XP or 7.
    pub style: BarStyle,
    /// "Show the classic desktop" (`desktop` in settings.txt).
    pub desktop: bool,
    pub windows_key: WindowsKey,
    pub start_with_windows: bool,
    /// "Check for a new version" (`update_check` in settings.txt; brief 125).
    pub update_check: bool,
    /// "Classic mouse pointers" (`pointers` in settings.txt; 2026-12-08): the setting as the person
    /// left it (`None`: untouched, no line written) and Windows' pointer settings, read only.
    pub pointers: properties::PointerChoice,
}

/// The look the bar starts in under the welcome (the owner, 2026-12-04: "the 98 look, classic bar
/// style"); `config::Config::default()`'s own look stays Windows 95 for a settings.txt without an
/// `era` line.
pub const START_ERA: Era = Era::Win98;

impl Default for Answers {
    fn default() -> Answers {
        let defaults = config::Config::default();
        Answers {
            era: START_ERA,
            style: defaults.bar_style,
            desktop: defaults.desktop,
            windows_key: defaults.windows_key,
            start_with_windows: false,
            update_check: defaults.update_check,
            pointers: properties::PointerChoice::new(defaults.pointers, Default::default()),
        }
    }
}

impl Answers {
    /// `text` (a settings file) with the answers in it; everything else as it was.
    pub fn settings(&self, text: &str) -> String {
        let text = config::with_setting(text, "era", self.era.setting());
        // `bar_style` as the Theme menu writes it: only when it differs from what the file says,
        // so a classic choice adds no line to a file that never had one.
        let text = if config::parse(&text).0.bar_style != self.style {
            config::with_setting(&text, "bar_style", self.style.setting())
        } else {
            text
        };
        let text = config::with_setting(&text, "desktop", if self.desktop { "yes" } else { "no" });
        let text = config::with_setting(&text, "update_check", if self.update_check { "yes" } else { "no" });
        // Only a choice that differs from what the default gives on this PC writes its line; one
        // that is the default leaves the setting absent (the review of 2026-12-08, 6).
        let text = match self.pointers.setting {
            Some(on) => config::with_setting(&text, "pointers", if on { "yes" } else { "no" }),
            None => config::without_setting(&text, "pointers"),
        };
        config::with_setting(&text, "windows_key", self.windows_key.setting())
    }

    /// The look Bevel95's own windows are drawn in with these answers: the classic look, or the
    /// 2000 look under XP and 7 (as the bar's `set_era` does).
    pub fn shown_era(&self) -> Era {
        // 2000 under a later style, 95 under 3.1 (`theme::era_under`).
        crate::theme::era_under(self.era, self.style)
    }
}

/// The settings-file line that asks for the welcome (a fresh portable copy's, `PORTABLE_LINES`).
pub const KEY: &str = "welcome";

/// What the portable zip's settings.txt holds below `config::DEFAULT_FILE`: the welcome shows at the
/// copy's first start, and OK takes the line away.
pub const PORTABLE_LINES: &str = "\n# A new portable copy: Bevel95 asks how it should look at its first start, then takes this line away.\nwelcome = show\n";

/// The portable zip's settings.txt.
pub fn portable_file() -> String {
    format!("{}{PORTABLE_LINES}", config::DEFAULT_FILE)
}

/// What the installer's finish step writes below `config::DEFAULT_FILE` for a new installed copy
/// (the review of 2026-12-05, W9: an older one file's Setup takes a copy without a settings.txt for
/// a first run and installs over it without asking).
pub const INSTALLED_LINES: &str = "\n# A new installed copy: Bevel95 asks how it should look at its first start, then takes this line away.\nwelcome = show\n";

/// A new installed copy's settings.txt.
pub fn installed_file() -> String {
    format!("{}{INSTALLED_LINES}", config::DEFAULT_FILE)
}

/// Whether the bar shows the welcome at its start: `settings` is its settings.txt (None: there is
/// none). Only a file that cannot be read is never taken for a first start (the caller passes it
/// as `Some` of nothing readable: it shows no welcome, the bar runs on the defaults as ever).
pub fn wanted(settings: Option<&str>) -> bool {
    match settings {
        None => true,
        Some(text) => asks(text),
    }
}

/// Whether `text` holds the line `welcome = show`.
fn asks(text: &str) -> bool {
    text.lines().any(|line| {
        let setting = line.split('#').next().unwrap_or("");
        setting.split_once('=').is_some_and(|(k, v)| k.trim().eq_ignore_ascii_case(KEY) && v.trim().eq_ignore_ascii_case("show"))
    })
}

/// The settings the bar starts on under the welcome: `held` (the file's text, or the defaults'
/// when there is none) in the default look.
pub fn starting_text(held: &str) -> String {
    config::with_setting(held, "era", START_ERA.setting())
}

/// What OK writes: `held` (the settings as the bar's own saves left them while the window was
/// open: the look, the size, the desktop) with the answers in, and without the `welcome` line.
pub fn settings_text(answers: &Answers, held: &str) -> String {
    let text = answers.settings(held);
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let setting = line.split('#').next().unwrap_or("");
            let ours = setting.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(KEY));
            // (and the comment line the zip put above it)
            ours.then_some(()).is_none() && !line.starts_with("# A new portable copy:") && !line.starts_with("# A new installed copy:")
        })
        .collect();
    let mut out = kept.join("\n") + "\n";
    // The blank line the zip's lines began with.
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}

/// The settings the welcome shows or changes (the look, the bar style, each style's size, the desktop
/// and its own boxes' lines).
pub const ITS_KEYS: [&str; 10] =
    ["era", "bar_style", "scale", "scale_xp", "scale_7", "scale_vista", "desktop", "windows_key", "update_check", "pointers"];

/// The key of a settings line (`None`: a comment or blank line).
fn key_of(line: &str) -> Option<String> {
    let setting = line.split('#').next().unwrap_or("");
    setting.split_once('=').map(|(k, _)| k.trim().to_ascii_lowercase())
}

/// The owner's trial closed with X: `held` (the settings as the bar's saves left them during the
/// trial) with every line of the welcome's own (`ITS_KEYS`) as it was in `original` (the file at the
/// trial's start; a line it did not have is taken out). What the bar's menus changed meanwhile that
/// the welcome does not show (colors, Quick Launch, ...) is kept, so the file agrees with the bar.
pub fn put_back_keys(held: &str, original: &str) -> String {
    let ours = |line: &str| key_of(line).is_some_and(|k| ITS_KEYS.contains(&k.as_str()));
    let was = |key: &str| original.lines().find(|l| key_of(l).as_deref() == Some(key));
    let mut done: Vec<String> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    for line in held.lines() {
        if !ours(line) {
            lines.push(line.to_string());
            continue;
        }
        let key = key_of(line).unwrap_or_default();
        if done.contains(&key) {
            continue;
        }
        if let Some(old) = was(&key) {
            lines.push(old.to_string());
        }
        done.push(key);
    }
    for key in ITS_KEYS {
        if !done.iter().any(|d| d == key)
            && let Some(old) = was(key)
        {
            lines.push(old.to_string());
        }
    }
    lines.join("\n") + "\n"
}

pub const TITLE: &str = concat!("Welcome to ", crate::product_name!());
const INTRO: &str = concat!("Choose how ", crate::product_name!(), " looks and what it does. The taskbar changes as you choose.");
/// Under the questions, above OK (the owner, 2026-12-04).
pub const NOTE: &str = concat!(
    "You can change all of this later in ",
    crate::product_name!(),
    " Settings. Ctrl+Win+T switches back to Windows' taskbar at any time."
);
/// Under the note, on a line of its own, when the copy has its exit shortcut on the desktop
/// (2026-12-06: the way back that needs no other file of Bevel95's). PROVISIONAL: the words.
pub const EXIT_NOTE: &str = concat!(
    "To return to the Windows taskbar at any time, use the Exit ",
    crate::product_name!(),
    " shortcut on your desktop."
);
const START_LABEL: &str = concat!("&Start ", crate::product_name!(), " when Windows starts");
const DESKTOP_LABEL: &str = "Show the classic &desktop";
const UPDATE_LABEL: &str = "Check for a &new version";
/// Ours, PROVISIONAL (as Bevel95 Settings' box).
const POINTERS_LABEL: &str = "Classic mouse &pointers";
const LOOK_GROUP: &str = "Look";
const SIZE_GROUP: &str = "Size";
const KEY_GROUP: &str = "The Windows key opens";
/// The looks, in the Theme menu's order (`theme::LOOKS`): the three classic ones in the group's
/// first row, Windows XP and 7 in its second, under the first two.
const SIX_LOOKS: [(Era, BarStyle, &str); 6] = [
    (Era::Win95, BarStyle::Classic, "Windows 9&5"),
    (Era::Win98, BarStyle::Classic, "Windows 9&8"),
    (Era::Win2000, BarStyle::Classic, "Windows &2000"),
    (Era::Win2000, BarStyle::Xp, "Windows &XP"),
    (Era::Win2000, BarStyle::Vista, "Windows &Vista"),
    (Era::Win2000, BarStyle::Seven, "Windows &7"),
];
const FIVE_LOOKS: [(Era, BarStyle, &str); 5] = [
    (Era::Win95, BarStyle::Classic, "Windows 9&5"),
    (Era::Win98, BarStyle::Classic, "Windows 9&8"),
    (Era::Win2000, BarStyle::Classic, "Windows &2000"),
    (Era::Win2000, BarStyle::Xp, "Windows &XP"),
    (Era::Win2000, BarStyle::Seven, "Windows &7"),
];
/// With Windows 3.1 first (`theme::WIN31_OFFERED`, 2026-12-10): three rows of three, Windows 7
/// alone in the third.
const SEVEN_LOOKS: [(Era, BarStyle, &str); 7] = [
    (Era::Win95, BarStyle::Win31, "Windows &3.1"),
    (Era::Win95, BarStyle::Classic, "Windows 9&5"),
    (Era::Win98, BarStyle::Classic, "Windows 9&8"),
    (Era::Win2000, BarStyle::Classic, "Windows &2000"),
    (Era::Win2000, BarStyle::Xp, "Windows &XP"),
    (Era::Win2000, BarStyle::Vista, "Windows &Vista"),
    (Era::Win2000, BarStyle::Seven, "Windows &7"),
];
/// Vista between XP and 7 once it is offered (`theme::VISTA_OFFERED`); Windows 3.1 first once it is
/// (`theme::WIN31_OFFERED`).
pub const LOOKS: &[(Era, BarStyle, &str)] = if crate::theme::WIN31_OFFERED {
    &SEVEN_LOOKS
} else if crate::theme::VISTA_OFFERED {
    &SIX_LOOKS
} else {
    &FIVE_LOOKS
};
const LOOKS_PER_ROW: usize = 3;
/// The whole sizes of the Size menu (`config::MENU_SCALES`): 1× to 4×. The welcome lists only those
/// at which it fits the screen (`sizes_that_fit`), always 1×.
pub const SIZES: [Scale; 4] = [Scale::whole(1), Scale::whole(2), Scale::whole(3), Scale::whole(4)];
/// Under the Size row when a larger size was left out (2026-12-05: at 3× and 4× the welcome was
/// taller than a 1080p screen).
pub const SIZE_NOTE: &str = concat!("Larger sizes can be chosen later in ", crate::product_name!(), " Settings.");
/// What the Windows key can open.
pub const KEYS: [(WindowsKey, &str); 2] =
    [(WindowsKey::Find, "&Quick Search, to find programs by typing"), (WindowsKey::Start, "The Start &menu")];
const WIDTH: i32 = 344;
const TEXT_X: i32 = 14;
const TEXT_Y: i32 = 32;
const ROW: i32 = 20;
const CHECK_X: i32 = 20;
const GROUP_X: i32 = 10;
const LOOK_STEP: i32 = 100;
const SIZE_STEP: i32 = 60;
const BUTTON: (i32, i32) = (75, 23);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    TitleClose,
    /// One of the looks (`LOOKS`).
    Look(usize),
    /// One of the sizes (`SIZES`).
    Size(usize),
    Desktop,
    /// What the Windows key opens (`KEYS`).
    WindowsKey(usize),
    StartWithWindows,
    UpdateCheck,
    /// The look's mouse pointers, previewed at once (the bar puts them on or off; saved at OK).
    Pointers,
    Ok,
    /// Only the owner's trial (`Welcome::trial`): the title's X and Esc put everything back. No
    /// button of its own.
    Cancel,
}

/// What a click asks of the running bar: the message its menus send for the same choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The Theme menu's entry `index` (`bar_menu::theme_at`; `theme::LOOKS`).
    Look(usize),
    /// The Size menu's whole size.
    Size(Scale),
    /// The Bevel95 menu's desktop entry (`BarCommand::DesktopOn`/`DesktopOff`).
    Desktop(crate::bar_menu::BarCommand),
}

/// The window's state.
#[derive(Clone, Debug)]
pub struct Welcome {
    pub answers: Answers,
    /// The bar's size now (a whole one shows its option chosen).
    pub size: Scale,
    pub focus: Part,
    pub pressed: Option<Part>,
    /// Access keys underlined and focus shown (95 and 98 always; 2000 after a key).
    pub keys: bool,
    /// The owner's way to see it again: X and Esc put everything back (`Part::Cancel`).
    pub trial: bool,
    /// How many of `SIZES` the Size row lists (1 to 4; `sizes_that_fit`). Fewer than all: the
    /// row's note (`SIZE_NOTE`) shows under it.
    pub listed: usize,
    /// The copy has its exit shortcut on the desktop (the installed copy; a portable copy that made
    /// its shortcuts): the line `EXIT_NOTE` shows under the note.
    pub exit_shortcut: bool,
}

impl Welcome {
    /// Over a bar showing `answers`' look at `size`, every size listed.
    pub fn new(answers: Answers, size: Scale) -> Welcome {
        let mut w = Welcome {
            answers,
            size,
            focus: Part::Look(0),
            pressed: None,
            keys: answers.shown_era().always_shows_keys(),
            trial: false,
            listed: SIZES.len(),
            exit_shortcut: false,
        };
        w.focus = Part::Look(w.look_index());
        w
    }

    /// The same, listing only the first `listed` sizes (at least 1×).
    pub fn with_sizes(self, listed: usize) -> Welcome {
        Welcome { listed: listed.clamp(1, SIZES.len()), ..self }
    }

    /// The same, with the line about the desktop's exit shortcut when the copy has one.
    pub fn with_exit_shortcut(self, exit_shortcut: bool) -> Welcome {
        Welcome { exit_shortcut, ..self }
    }

    /// Whether a size was left out (the note shows).
    pub fn reduced(&self) -> bool {
        self.listed < SIZES.len()
    }

    /// The owner's trial over the settings in force.
    pub fn trial(answers: Answers, size: Scale) -> Welcome {
        Welcome { trial: true, ..Welcome::new(answers, size) }
    }

    /// The look the window is drawn in.
    pub fn era(&self) -> Era {
        self.answers.shown_era()
    }

    /// The bar changed its look, size or desktop (from this window or from anywhere else): the
    /// window shows what the bar shows.
    pub fn follow(&mut self, era: Era, style: BarStyle, size: Scale, desktop: bool) {
        if !style.is_later() {
            self.answers.era = era;
        }
        self.answers.style = style;
        self.size = size;
        self.answers.desktop = desktop;
        if !self.era().always_shows_keys() {
            // (2000's rule: the underlines stay once a key was used)
        } else {
            self.keys = true;
        }
    }

    /// The chosen look's place in `LOOKS`.
    pub fn look_index(&self) -> usize {
        let a = &self.answers;
        // A later style or 3.1 whatever era settings.txt has beside it.
        LOOKS.iter().position(|&(era, style, _)| style == a.style && (style != BarStyle::Classic || era == a.era)).unwrap_or(0)
    }

    /// The size chosen in the row: None for a size it does not list (a quarter size, or in the
    /// `--welcome` trial a larger size than fits: kept unless another is clicked).
    fn size_index(&self) -> Option<usize> {
        SIZES[..self.listed].iter().position(|s| s.quarters() == self.size.quarters())
    }

    fn key_index(&self) -> usize {
        KEYS.iter().position(|&(key, _)| key == self.answers.windows_key).unwrap_or(0)
    }

    pub fn enabled(&self, part: Part) -> bool {
        match part {
            // Windows 7 shows no desktop of Bevel95's (`BarCommand::shows_nothing_under`): the
            // box is grayed with its tick kept (XP has its own desktop).
            Part::Desktop => true,
            // Windows' accessibility pointers are never touched (`system_pointers::decide`).
            Part::Pointers => !self.answers.pointers.facts.accessibility,
            _ => true,
        }
    }

    /// What `part`, just activated, asks of the bar (None: nothing to carry out there).
    pub fn change_of(&self, part: Part) -> Option<Change> {
        match part {
            Part::Look(i) => {
                let (era, style, _) = *LOOKS.get(i)?;
                Some(Change::Look(crate::theme::look_code(era, style)))
            }
            Part::Size(i) => SIZES[..self.listed].get(i).map(|&s| Change::Size(s)),
            Part::Desktop => Some(Change::Desktop(if self.answers.desktop {
                crate::bar_menu::BarCommand::DesktopOn
            } else {
                crate::bar_menu::BarCommand::DesktopOff
            })),
            _ => None,
        }
    }
}

/// Where everything goes, at 1×.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WelcomeLayout {
    pub height: i32,
    pub lines: Vec<String>,
    pub note: Vec<String>,
    pub note_y: i32,
    /// Where the Size row's note goes (None: every size is listed).
    pub size_note_y: Option<i32>,
    pub parts: Vec<(Part, Rect)>,
    pub groups: Vec<(&'static str, Rect)>,
}

impl WelcomeLayout {
    pub fn rect(&self, part: Part) -> Option<Rect> {
        self.parts.iter().find(|(p, _)| *p == part).map(|&(_, r)| r)
    }
}

/// The layout with the first `listed` sizes in the Size row (and its note when fewer than all).
pub fn layout(font: &Font, listed: usize) -> WelcomeLayout {
    layout_with(font, listed, false)
}

/// `layout`, with the line about the desktop's exit shortcut under the note when `exit_shortcut`
/// (`EXIT_NOTE`, a paragraph of its own).
pub fn layout_with(font: &Font, listed: usize, exit_shortcut: bool) -> WelcomeLayout {
    let listed = listed.clamp(1, SIZES.len());
    let lines = dialog::wrap(font, INTRO, WIDTH - 2 * TEXT_X);
    let mut parts = vec![(Part::TitleClose, dialog::title_button_rects(WIDTH).1)];
    let mut groups = Vec::new();
    let group_w = WIDTH - 2 * GROUP_X;
    let mut y = TEXT_Y + lines.len() as i32 * font.height + 10;
    // The looks: rows of three (as Setup's questions page had them); with Windows 3.1 first, three
    // rows (3.1, 95, 98; 2000, XP, Vista; 7), the group and everything under it one row lower.
    let rows = LOOKS.len().div_ceil(LOOKS_PER_ROW) as i32;
    let look_h = 40 + (rows - 1) * ROW;
    groups.push((LOOK_GROUP, Rect::new(GROUP_X, y, group_w, look_h)));
    for (i, (_, _, label)) in LOOKS.iter().enumerate() {
        let (col, row) = ((i % LOOKS_PER_ROW) as i32, (i / LOOKS_PER_ROW) as i32);
        parts.push((Part::Look(i), option_rect(font, GROUP_X + 10 + col * LOOK_STEP, y + 16 + row * ROW, label)));
    }
    y += look_h + 6;
    // The sizes: one row, the note under it when a size was left out.
    let (size_h, size_note_y) = if listed < SIZES.len() { (36 + font.height + 4, Some(y + 36)) } else { (40, None) };
    groups.push((SIZE_GROUP, Rect::new(GROUP_X, y, group_w, size_h)));
    for (i, size) in SIZES[..listed].iter().enumerate() {
        parts.push((Part::Size(i), option_rect(font, GROUP_X + 10 + i as i32 * SIZE_STEP, y + 16, &size_label(*size))));
    }
    y += size_h + 8;
    parts.push((Part::Desktop, check_rect(font, CHECK_X, y, DESKTOP_LABEL)));
    y += ROW + 8;
    groups.push((KEY_GROUP, Rect::new(GROUP_X, y, group_w, 16 + KEYS.len() as i32 * ROW + 2)));
    for (i, (_, label)) in KEYS.iter().enumerate() {
        parts.push((Part::WindowsKey(i), option_rect(font, GROUP_X + 10, y + 16 + i as i32 * ROW, label)));
    }
    y += 16 + KEYS.len() as i32 * ROW + 2 + 8;
    parts.push((Part::StartWithWindows, check_rect(font, CHECK_X, y, START_LABEL)));
    y += ROW;
    parts.push((Part::UpdateCheck, check_rect(font, CHECK_X, y, UPDATE_LABEL)));
    y += ROW;
    parts.push((Part::Pointers, check_rect(font, CHECK_X, y, POINTERS_LABEL)));
    y += ROW + 4;
    let mut note = dialog::wrap(font, NOTE, WIDTH - 2 * TEXT_X);
    if exit_shortcut {
        note.extend(dialog::wrap(font, EXIT_NOTE, WIDTH - 2 * TEXT_X));
    }
    let note_y = y;
    y += note.len() as i32 * font.height;
    let buttons_y = y + 12;
    parts.push((Part::Ok, Rect::new(WIDTH - 10 - BUTTON.0, buttons_y, BUTTON.0, BUTTON.1)));
    WelcomeLayout { height: buttons_y + BUTTON.1 + 12, lines, note, note_y, size_note_y, parts, groups }
}

/// The welcome's size at 1× (width, height) listing the first `listed` sizes, in its tallest look's
/// layout: the letters of every look (MS Sans Serif for 95 and 98, Tahoma for 2000, XP and 7), with
/// the rows XP's frame adds above it, and the line about the exit shortcut (so what is listed fits
/// with it or without).
pub fn tallest_size(listed: usize) -> (i32, i32) {
    let height = [Era::Win95, Era::Win98, Era::Win2000]
        .iter()
        .filter_map(|&era| {
            let t = crate::theme::theme(era);
            crate::text::stored(t.font_face, t.font_px, false)
        })
        .map(|font| layout_with(&font, listed, true).height)
        .max()
        .unwrap_or(0);
    (WIDTH, height + crate::luna::TALLER)
}

/// How many of `SIZES` the welcome lists on a screen whose work area is `work_w` x `work_h` pixels:
/// the largest size at which the welcome itself (`tallest_size`, with the note when a size is left
/// out) fits whole. 1× is always listed.
pub fn sizes_that_fit(work_w: i32, work_h: i32) -> usize {
    let fits = |n: usize| {
        let (w, h) = tallest_size(n);
        let k = n as i32;
        w * k <= work_w && h * k <= work_h
    };
    (1..=SIZES.len()).rev().find(|&n| fits(n)).unwrap_or(1)
}

/// The size a first start opens the welcome at: the bar's own default (`now`), lowered to the largest
/// listed size when it is not listed (None: kept).
pub fn first_size(now: Scale, listed: usize) -> Option<Scale> {
    let largest = SIZES[listed.clamp(1, SIZES.len()) - 1];
    (now.quarters() > largest.quarters()).then_some(largest)
}

/// A size's label, as the Size menu writes it ("2×").
fn size_label(size: Scale) -> String {
    format!("{size}\u{d7}")
}

pub fn paint(fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, w: &Welcome, l: &WelcomeLayout) {
    let c = &theme.colors;
    let font = fonts.regular;
    let keys = w.keys;
    let held = |part: Part| w.pressed == Some(part);
    let buttons = TitleButtons { help: None, close: l.rect(Part::TitleClose).map(|r| (r, held(Part::TitleClose))) };
    dialog::window_frame(fb, theme, fonts, w.era(), TITLE, &buttons);
    for (i, line) in l.lines.iter().enumerate() {
        font.draw(fb, TEXT_X, TEXT_Y + i as i32 * font.height, line, c.text);
    }
    for (i, line) in l.note.iter().enumerate() {
        font.draw(fb, TEXT_X, l.note_y + i as i32 * font.height, line, c.text);
    }
    if let Some(y) = l.size_note_y {
        font.draw(fb, GROUP_X + 10, y, SIZE_NOTE, c.text);
    }
    for &(label, r) in &l.groups {
        properties::group_box(fb, c, font, r, label, keys);
    }
    for &(part, r) in &l.parts {
        let focused = w.focus == part;
        match part {
            Part::Look(i) => paint_option(fb, theme, font, r, LOOKS[i].2, w.look_index() == i, focused, keys),
            Part::Size(i) => paint_option(fb, theme, font, r, &size_label(SIZES[i]), w.size_index() == Some(i), focused, keys),
            Part::WindowsKey(i) => paint_option(fb, theme, font, r, KEYS[i].1, w.key_index() == i, focused, keys),
            Part::Desktop => {
                paint_check_in(fb, theme, font, r, DESKTOP_LABEL, w.answers.desktop, held(part), focused, keys, w.enabled(part));
            }
            Part::StartWithWindows => {
                paint_check_in(fb, theme, font, r, START_LABEL, w.answers.start_with_windows, held(part), focused, keys, true);
            }
            Part::UpdateCheck => paint_check_in(fb, theme, font, r, UPDATE_LABEL, w.answers.update_check, held(part), focused, keys, true),
            Part::Pointers => {
                paint_check_in(fb, theme, font, r, POINTERS_LABEL, w.answers.pointers.on(), held(part), focused, keys, w.enabled(part));
            }
            Part::Ok => dialog::push_button(fb, theme, font, r, "OK", true, held(part), focused && keys, true, keys),
            Part::TitleClose | Part::Cancel => {}
        }
    }
}

/// The welcome as a window of the control kit.
#[derive(Clone, Debug)]
pub struct WelcomeWindow {
    pub welcome: Welcome,
    pub layout: WelcomeLayout,
}

impl WelcomeWindow {
    pub fn new(welcome: Welcome, font: &Font) -> WelcomeWindow {
        let layout = layout_with(font, welcome.listed, welcome.exit_shortcut);
        WelcomeWindow { welcome, layout }
    }

    /// Picks a look: the bar is asked to show it (`Effect::Activate(Part::Look)`); the window
    /// follows once it does.
    fn choose_look(&mut self, i: usize) -> Vec<Effect<Part>> {
        let i = i.min(LOOKS.len() - 1);
        self.welcome.focus = Part::Look(i);
        if self.welcome.look_index() == i {
            return Vec::new();
        }
        let (era, style, _) = LOOKS[i];
        if !style.is_later() {
            self.welcome.answers.era = era;
        }
        self.welcome.answers.style = style;
        vec![Effect::Activate(Part::Look(i))]
    }

    fn choose_size(&mut self, i: usize) -> Vec<Effect<Part>> {
        let i = i.min(self.welcome.listed - 1);
        self.welcome.focus = Part::Size(i);
        if self.welcome.size_index() == Some(i) {
            return Vec::new();
        }
        self.welcome.size = SIZES[i];
        vec![Effect::Activate(Part::Size(i))]
    }

    fn choose_key(&mut self, i: usize) {
        let i = i.min(KEYS.len() - 1);
        self.welcome.answers.windows_key = KEYS[i].0;
        self.welcome.focus = Part::WindowsKey(i);
    }

    /// A check box: the desktop's goes to the bar at once.
    fn toggle(&mut self, part: Part) -> Vec<Effect<Part>> {
        let enabled = self.welcome.enabled(part);
        let a = &mut self.welcome.answers;
        match part {
            Part::Desktop if enabled => {
                a.desktop = !a.desktop;
                return vec![Effect::Activate(Part::Desktop)];
            }
            Part::StartWithWindows => a.start_with_windows = !a.start_with_windows,
            Part::UpdateCheck => a.update_check = !a.update_check,
            // Previewed at once (the bar puts the look's pointers on or off); saved at OK. Back at
            // what the default gives here: absent again (`PointerChoice::flip`).
            Part::Pointers if enabled => {
                a.pointers.flip();
                return vec![Effect::Activate(Part::Pointers)];
            }
            _ => {}
        }
        Vec::new()
    }

    /// What the title's X and Esc do: OK, or in the owner's trial put everything back.
    fn closing(&self) -> Part {
        if self.welcome.trial { Part::Cancel } else { Part::Ok }
    }
}

impl kit::Form for WelcomeWindow {
    type Part = Part;

    fn title(&self) -> &str {
        TITLE
    }
    fn size(&self) -> (i32, i32) {
        (WIDTH, self.layout.height)
    }
    fn layout(&mut self, fonts: &Fonts) {
        self.layout = layout_with(fonts.regular, self.welcome.listed, self.welcome.exit_shortcut);
    }
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        paint(fb, theme, fonts, &self.welcome, &self.layout);
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        self.layout.parts.iter().find(|(_, r)| r.contains(x, y)).map(|&(p, _)| p)
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        self.layout.rect(part)
    }
    fn enabled(&self, part: Part) -> bool {
        self.welcome.enabled(part)
    }
    fn focus(&self) -> Part {
        self.welcome.focus
    }
    fn set_focus(&mut self, part: Part) {
        self.welcome.focus = part;
    }
    fn tab_stops(&self) -> Vec<Part> {
        let size = Part::Size(self.welcome.size_index().unwrap_or(0));
        [
            Part::Look(self.welcome.look_index()),
            size,
            Part::Desktop,
            Part::WindowsKey(self.welcome.key_index()),
            Part::StartWithWindows,
            Part::UpdateCheck,
            Part::Pointers,
            Part::Ok,
        ]
        .into_iter()
        .filter(|&p| self.welcome.enabled(p))
        .collect()
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.welcome.pressed = part;
    }
    fn show_keys(&mut self) {
        self.welcome.keys = true;
    }
    fn enter(&self) -> Part {
        Part::Ok
    }
    fn escape(&self) -> Part {
        self.closing()
    }
    fn key(&mut self, key: Key, _mods: Mods) -> Option<Vec<Effect<Part>>> {
        let (up, down) = (matches!(key, Key::Up | Key::Left), matches!(key, Key::Down | Key::Right));
        if !up && !down {
            return None;
        }
        let step = |i: usize| if down { i + 1 } else { i.saturating_sub(1) };
        match self.welcome.focus {
            Part::Look(i) => Some(self.choose_look(step(i))),
            Part::Size(i) => Some(self.choose_size(step(i))),
            Part::WindowsKey(i) => {
                self.choose_key(step(i));
                Some(Vec::new())
            }
            _ => None,
        }
    }
    /// No text fields: a letter or digit is an access key, with or without Alt.
    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if ch.is_alphanumeric() { self.access(ch) } else { Vec::new() }
    }
    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        if let Some(i) = LOOKS.iter().position(|(_, _, label)| has_key(label, ch)) {
            return self.choose_look(i);
        }
        if let Some(i) = KEYS.iter().position(|(_, label)| has_key(label, ch)) {
            self.choose_key(i);
            return Vec::new();
        }
        for (label, part) in [
            (DESKTOP_LABEL, Part::Desktop),
            (START_LABEL, Part::StartWithWindows),
            (UPDATE_LABEL, Part::UpdateCheck),
            (POINTERS_LABEL, Part::Pointers),
        ] {
            if has_key(label, ch) {
                if !self.welcome.enabled(part) {
                    return Vec::new();
                }
                self.welcome.focus = part;
                return self.toggle(part);
            }
        }
        Vec::new()
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        match self.welcome.focus {
            f @ (Part::Desktop | Part::StartWithWindows | Part::UpdateCheck | Part::Pointers) => self.toggle(f),
            Part::Ok => vec![Effect::Activate(Part::Ok)],
            _ => Vec::new(),
        }
    }
    fn press(&mut self, part: Option<Part>, _x: i32, _y: i32) -> Press<Part> {
        let first = |effects: Vec<Effect<Part>>| match effects.first() {
            Some(&Effect::Activate(p)) => Press::Act(p),
            _ => Press::Done,
        };
        match part {
            Some(Part::Look(i)) => first(self.choose_look(i)),
            Some(Part::Size(i)) => first(self.choose_size(i)),
            Some(Part::WindowsKey(i)) => {
                self.choose_key(i);
                Press::Done
            }
            // Grayed out (the desktop under 7): a press does nothing.
            Some(Part::Desktop) if !self.welcome.enabled(Part::Desktop) => Press::Nothing,
            Some(Part::Pointers) if !self.welcome.enabled(Part::Pointers) => Press::Nothing,
            Some(p @ (Part::Desktop | Part::StartWithWindows | Part::UpdateCheck | Part::Pointers | Part::Ok)) => {
                self.welcome.focus = p;
                Press::Hold(p)
            }
            Some(Part::TitleClose) => Press::Hold(Part::TitleClose),
            Some(Part::Cancel) | None => Press::Nothing,
        }
    }
    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        match part {
            Part::Desktop | Part::StartWithWindows | Part::UpdateCheck | Part::Pointers => self.toggle(part),
            // The title's X: as OK (or, in the owner's trial, as Cancel).
            Part::TitleClose => vec![Effect::Activate(self.closing())],
            _ => vec![Effect::Activate(part)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar_menu::{self, BarCommand, BarEntry};
    use crate::kit::{Controller, Form};

    fn font() -> Font {
        Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap()
    }

    fn window() -> WelcomeWindow {
        WelcomeWindow::new(Welcome::new(Answers::default(), Scale::whole(2)), &font())
    }

    /// Shown only where there is no settings.txt of Bevel95's, or a fresh portable copy's with its
    /// `welcome = show` line; never over a file a person already has (an update, a copy set up
    /// before), and never again once OK took the line away.
    #[test]
    fn shown_only_without_settings() {
        assert!(wanted(None), "a fresh install: no settings.txt");
        assert!(wanted(Some(&portable_file())), "a fresh portable copy from the zip");
        assert!(portable_file().starts_with(config::DEFAULT_FILE), "the zip's file keeps the mark, its first line");
        assert!(!wanted(Some(config::DEFAULT_FILE)), "an older portable copy, or one set up before");
        assert!(!wanted(Some("")), "an empty (or unreadable) file is never a first start");
        assert!(!wanted(Some("# welcome = show\n")), "a comment asks nothing");
        assert!(wanted(Some("era = win95\nWelcome = SHOW\n")));
        // After OK the line is gone, and the file says nothing the parser does not know.
        let after = settings_text(&Answers::default(), &starting_text(&portable_file()));
        assert!(!wanted(Some(&after)));
        let (_, warnings) = config::parse(&portable_file());
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(after, Answers::default().settings(config::DEFAULT_FILE), "the zip's copy ends with the installed copy's file");
        // A new installed copy's file (W9): the welcome shows; OK leaves the same file.
        assert!(wanted(Some(&installed_file())));
        assert!(config::parse(&installed_file()).1.is_empty());
        let after = settings_text(&Answers::default(), &starting_text(&installed_file()));
        assert!(!wanted(Some(&after)) && !after.contains("installed copy"));
        assert_eq!(after, Answers::default().settings(config::DEFAULT_FILE));
    }

    /// OK, the title's X and Esc all end the window the same way (`Part::Ok`), so they write the
    /// same file; with the defaults it is exactly what Setup's questions page wrote for the 98
    /// look, and the chosen size goes in as the Size menu writes it.
    #[test]
    fn ok_x_and_esc_write_the_same_file() {
        let mut w = window();
        let mut c = Controller::default();
        assert_eq!(c.key(&mut w, Key::Escape, Mods::default()), vec![Effect::Activate(Part::Ok)]);
        assert_eq!(c.key(&mut w, Key::Enter, Mods::default()), vec![Effect::Activate(Part::Ok)]);
        let activated = |effects: Vec<Effect<Part>>| -> Vec<Effect<Part>> { effects.into_iter().filter(|e| matches!(e, Effect::Activate(_))).collect() };
        let x = w.layout.rect(Part::TitleClose).unwrap();
        let mut effects = c.mouse_down(&mut w, x.x + 2, x.y + 2);
        effects.extend(c.mouse_up(&mut w, x.x + 2, x.y + 2));
        assert_eq!(activated(effects), vec![Effect::Activate(Part::Ok)], "the title's X");
        let ok = w.layout.rect(Part::Ok).unwrap();
        let mut effects = c.mouse_down(&mut w, ok.x + 3, ok.y + 3);
        effects.extend(c.mouse_up(&mut w, ok.x + 3, ok.y + 3));
        assert_eq!(activated(effects), vec![Effect::Activate(Part::Ok)]);
        // What the bar starts on and what OK writes with the defaults.
        let held = starting_text(config::DEFAULT_FILE);
        let written = settings_text(&w.welcome.answers, &held);
        assert_eq!(written, Answers { era: Era::Win98, ..Answers::default() }.settings(config::DEFAULT_FILE));
        assert_eq!(config::parse(&written).0.era, Era::Win98);
        // A size kept by the bar's own save (held meanwhile) stays in.
        let sized = config::with_setting(&held, config::scale_key(BarStyle::Classic), &Scale::whole(3).label());
        let written = settings_text(&w.welcome.answers, &sized);
        assert_eq!(config::parse(&written).0.scale, Some(Scale::whole(3)));
        let (_, warnings) = config::parse(&written);
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    /// The trial's X (W4, W5): the welcome's own lines go back to what the file said at the trial's
    /// start (a failed XP style's `bar_style = xp` included); what the bar's menus changed meanwhile
    /// stays.
    #[test]
    fn the_trials_x_puts_back_only_its_own_lines() {
        let original = "# Bevel95 settings\nera = win2000\nbar_style = xp\nscale_xp = 2\ndesktop = yes\nquick_launch = yes\n";
        assert_eq!(put_back_keys(original, original), original, "nothing changed: nothing to write");
        let held = "# Bevel95 settings\nera = win98\nbar_style = classic\nscale_xp = 2\ndesktop = no\nquick_launch = yes\nscale = 3\ncolors = 16\n";
        let back = put_back_keys(held, original);
        let (b, o) = (config::parse(&back).0, config::parse(original).0);
        assert_eq!((b.era, b.bar_style, b.scale, b.scale_xp, b.desktop), (o.era, o.bar_style, o.scale, o.scale_xp, o.desktop));
        assert!(back.contains("bar_style = xp") && !back.contains("scale = 3"), "{back}");
        assert!(back.contains("colors = 16"), "the Colors menu's change stays: {back}");
    }

    /// The owner's trial: X and Esc put everything back (no button of its own); OK is OK.
    #[test]
    fn the_owners_trial_cancels_with_x_and_esc() {
        let mut w = WelcomeWindow::new(Welcome::trial(Answers::default(), Scale::whole(2)), &font());
        let mut c = Controller::default();
        assert_eq!(c.key(&mut w, Key::Escape, Mods::default()), vec![Effect::Activate(Part::Cancel)]);
        assert_eq!(w.release(Part::TitleClose), vec![Effect::Activate(Part::Cancel)]);
        assert_eq!(c.key(&mut w, Key::Enter, Mods::default()), vec![Effect::Activate(Part::Ok)]);
        assert!(w.layout.rect(Part::Cancel).is_none());
    }

    /// Each click asks the bar for what its menus send for the same choice: a look the Theme
    /// menu's entry of that index, a size the Size menu's entry, the desktop the Bevel95 menu's
    /// desktop entry.
    #[test]
    fn each_click_maps_to_the_menus_command() {
        let mut w = window();
        let mut c = Controller::default();
        assert_eq!(w.welcome.look_index(), 2, "Windows 98 to start with (after 3.1 and 95)");
        // Every look by a click.
        for (i, &(era, style, _)) in LOOKS.iter().enumerate() {
            let r = w.layout.rect(Part::Look(i)).unwrap();
            let effects = c.mouse_down(&mut w, r.x + 2, r.y + 4);
            if i == w.welcome.look_index() && effects.is_empty() {
                continue;
            }
            assert_eq!(effects, vec![Effect::Activate(Part::Look(i))], "{i}");
            let Some(Change::Look(index)) = w.welcome.change_of(Part::Look(i)) else { panic!("{i}") };
            assert_eq!(crate::theme::look_of_code(index), Some((era, style)), "the look's code {index}");
            c.mouse_up(&mut w, r.x + 2, r.y + 4);
        }
        // Every size: the Size menu's entry with the same size.
        let menu: Vec<Scale> = config::MENU_SCALES.to_vec();
        for (i, size) in SIZES.iter().enumerate() {
            assert!(size.is_whole() && menu.contains(size), "{size} is one of the Size menu's whole sizes");
            assert_eq!(w.welcome.change_of(Part::Size(i)), Some(Change::Size(*size)));
        }
        assert_eq!(menu.iter().filter(|s| s.is_whole()).count(), SIZES.len(), "every whole size of the menu");
        let r = w.layout.rect(Part::Size(2)).unwrap();
        assert_eq!(c.mouse_down(&mut w, r.x + 2, r.y + 4), vec![Effect::Activate(Part::Size(2))]);
        assert_eq!(c.mouse_down(&mut w, r.x + 2, r.y + 4), vec![], "the size shown again asks nothing");
        // The desktop: off, then on, as the Bevel95 menu's entry for the desktop as it then is.
        c.access(&mut w, '8');
        for (shown_before, want) in [(true, BarCommand::DesktopOff), (false, BarCommand::DesktopOn)] {
            assert_eq!(w.welcome.answers.desktop, shown_before);
            assert_eq!(c.access(&mut w, 'd'), vec![Effect::Activate(Part::Desktop)]);
            assert_eq!(w.welcome.change_of(Part::Desktop), Some(Change::Desktop(want)));
            let own = bar_menu::Own { desktop: shown_before, desktop_key: true, find_key: false };
            let menu_command = (0..20).find_map(|i| match bar_menu::own_entry(own, i) {
                Some(BarEntry::Command(c @ (BarCommand::DesktopOn | BarCommand::DesktopOff))) => Some(c),
                _ => None,
            });
            assert_eq!(menu_command, Some(want));
        }
        // The two boxes and the Windows key need no preview: nothing goes to the bar.
        assert_eq!(c.access(&mut w, 's'), vec![]);
        assert_eq!(c.access(&mut w, 'n'), vec![]);
        assert_eq!(c.access(&mut w, 'm'), vec![]);
        assert_eq!(w.welcome.answers.windows_key, WindowsKey::Start);
        assert!(w.welcome.answers.start_with_windows && !w.welcome.answers.update_check);
        assert_eq!(w.welcome.change_of(Part::StartWithWindows), None);
    }

    /// The window follows the bar: a look, size or desktop changed anywhere shows here.
    #[test]
    fn the_window_follows_the_bar() {
        let mut w = window();
        w.welcome.follow(Era::Win2000, BarStyle::Xp, Scale::whole(3), false);
        assert_eq!((w.welcome.look_index(), w.welcome.size_index(), w.welcome.answers.desktop), (4, Some(2), false));
        assert_eq!(w.welcome.answers.era, Era::Win98, "under XP the classic look stays what it was");
        assert_eq!(w.welcome.era(), Era::Win2000, "drawn in the 2000 look under XP");
        w.welcome.follow(Era::Win2000, BarStyle::Seven, Scale::from_quarters(6), true);
        assert!(w.welcome.enabled(Part::Desktop) && w.tab_stops().contains(&Part::Desktop), "own desktop under 7 too (lot 3)");
        assert_eq!(w.welcome.size_index(), None, "a size between whole numbers chooses none");
        let mut c = Controller::default();
        assert_eq!(c.access(&mut w, 'd'), vec![Effect::Activate(Part::Desktop)], "its key works under 7 too (lot 3)");
        c.access(&mut w, '5');
        assert_eq!((w.welcome.answers.era, w.welcome.answers.style), (Era::Win95, BarStyle::Classic));
        assert!(w.welcome.enabled(Part::Desktop));
        // Windows 3.1 (offered since 2026-12-10): the first button, chosen by 3, over 95.
        assert_eq!(c.access(&mut w, '3'), vec![Effect::Activate(Part::Look(0))]);
        assert_eq!((w.welcome.answers.era, w.welcome.answers.style, w.welcome.look_index()), (Era::Win95, BarStyle::Win31, 0));
        w.welcome.follow(Era::Win98, BarStyle::Win31, Scale::whole(1), true);
        assert_eq!(w.welcome.look_index(), 0, "3.1 whatever era beside it");
    }

    /// The Size row lists a size only where the welcome, in its tallest look, fits the work area
    /// whole at that size; 1× always. Work areas with a 40-row taskbar.
    #[test]
    fn the_row_lists_only_sizes_that_fit() {
        for (work, want) in [
            ((1920, 1040), 2), // 1080p: 1× and 2×
            // 1440p: 1× and 2× since Windows 3.1's row (2026-12-10: the welcome 20 rows taller, 479
            // at 3× with the note; 3× was listed with six looks, 459)
            ((2560, 1400), 2),
            ((2560, 1440), 3), // 1440p without a taskbar (the 3.1 style)
            ((3840, 2120), 4), // 2160p: every size
            ((1024, 728), 1),  // 1024 x 768
            ((640, 440), 1),   // smaller than the welcome at 1×: still 1×
        ] {
            let n = sizes_that_fit(work.0, work.1);
            assert_eq!(n, want, "{work:?}");
            if n > 1 || tallest_size(1).1 <= work.1 {
                let (w, h) = tallest_size(n);
                assert!(w * n as i32 <= work.0 && h * n as i32 <= work.1, "{work:?}: {n}× fits");
            }
            if n < SIZES.len() {
                let (w, h) = tallest_size(n + 1);
                let k = n as i32 + 1;
                assert!(w * k > work.0 || h * k > work.1, "{work:?}: {k}× would not fit");
            }
        }
        // The tallest look: Tahoma's and MS Sans Serif's layouts, XP's frame above.
        assert!(tallest_size(4).1 >= layout(&font(), 4).height + crate::luna::TALLER);
        assert!(tallest_size(2).1 > tallest_size(4).1, "the note makes it taller");
        // The default size of a first start: lowered to the largest listed only when not listed.
        assert_eq!(first_size(Scale::whole(3), 2), Some(Scale::whole(2)));
        assert_eq!(first_size(Scale::whole(2), 2), None);
        assert_eq!(first_size(Scale::whole(1), 1), None);
        assert_eq!(first_size(Scale::whole(4), 1), Some(Scale::whole(1)));
    }

    /// Two sizes listed (a 1080p screen): the row shows 1× and 2× and the note; a click or key never
    /// reaches 3×. In the `--welcome` trial at 3× the row shows no size chosen, and the size stays
    /// unless another is clicked (nothing is asked of the bar).
    #[test]
    fn a_reduced_row_and_a_size_it_does_not_list() {
        let f = font();
        let mut w = WelcomeWindow::new(Welcome::new(Answers::default(), Scale::whole(2)).with_sizes(2), &f);
        assert!(w.welcome.reduced());
        assert!(w.layout.rect(Part::Size(1)).is_some() && w.layout.rect(Part::Size(2)).is_none());
        let note_y = w.layout.size_note_y.expect("the note under the row");
        let group = w.layout.groups.iter().find(|g| g.0 == SIZE_GROUP).unwrap().1;
        assert!(note_y >= w.layout.rect(Part::Size(0)).unwrap().y + 16 && note_y + f.height <= group.y + group.h);
        assert!(GROUP_X + 10 + f.measure(SIZE_NOTE) <= group.right() - 4, "the note fits its group");
        assert!(w.layout.height > layout(&f, 4).height);
        assert_eq!(layout(&f, 4).size_note_y, None);
        let mut c = Controller::default();
        let r = w.layout.rect(Part::Size(0)).unwrap();
        assert_eq!(c.mouse_down(&mut w, r.x + 2, r.y + 4), vec![Effect::Activate(Part::Size(0))]);
        c.mouse_up(&mut w, r.x + 2, r.y + 4);
        assert_eq!(c.key(&mut w, Key::Right, Mods::default()), vec![Effect::Activate(Part::Size(1))]);
        assert_eq!(c.key(&mut w, Key::Right, Mods::default()), vec![], "3× is not listed");
        assert_eq!(w.welcome.size, Scale::whole(2));
        assert_eq!(w.welcome.change_of(Part::Size(2)), None);
        // The `--welcome` trial at 3×.
        let mut w = WelcomeWindow::new(Welcome::trial(Answers::default(), Scale::whole(3)).with_sizes(2), &f);
        assert_eq!(w.welcome.size_index(), None, "no size chosen");
        assert!(w.tab_stops().contains(&Part::Size(0)));
        assert_eq!(c.key(&mut w, Key::Escape, Mods::default()), vec![Effect::Activate(Part::Cancel)]);
        assert_eq!(w.welcome.size, Scale::whole(3), "kept");
        assert_eq!(c.key(&mut w, Key::Enter, Mods::default()), vec![Effect::Activate(Part::Ok)]);
        assert_eq!(w.welcome.size, Scale::whole(3), "kept at OK too");
        assert_eq!(Welcome::new(Answers::default(), Scale::whole(1)).with_sizes(0).listed, 1, "1× always");
    }

    /// The layout: every part inside the window, the groups' options inside their groups, the
    /// note's lines inside, OK at the bottom right.
    #[test]
    fn the_layout_fits() {
        let w = window();
        let l = &w.layout;
        for &(part, r) in &l.parts {
            assert!(r.x >= 0 && r.right() <= WIDTH && r.y >= 0 && r.y + r.h <= l.height, "{part:?}");
        }
        for line in l.lines.iter().chain(&l.note) {
            assert!(TEXT_X + font().measure(line) <= WIDTH - TEXT_X, "{line}");
        }
        let group = |name: &str| l.groups.iter().find(|g| g.0 == name).unwrap().1;
        for (i, _) in LOOKS.iter().enumerate() {
            let r = l.rect(Part::Look(i)).unwrap();
            assert!(group(LOOK_GROUP).contains(r.x, r.y) && r.right() <= group(LOOK_GROUP).right(), "{i}");
        }
        for (i, _) in SIZES.iter().enumerate() {
            let r = l.rect(Part::Size(i)).unwrap();
            assert!(group(SIZE_GROUP).contains(r.x, r.y) && r.right() <= group(SIZE_GROUP).right(), "{i}");
        }
        let ok = l.rect(Part::Ok).unwrap();
        assert!(l.note_y + l.note.len() as i32 * font().height < ok.y);
        assert_eq!(
            w.tab_stops(),
            [Part::Look(2), Part::Size(1), Part::Desktop, Part::WindowsKey(0), Part::StartWithWindows, Part::UpdateCheck, Part::Pointers, Part::Ok]
        );
        assert!(NOTE.contains("Ctrl+Win+T") && NOTE.contains("Bevel95 Settings"));
    }

    /// The look's mouse pointers (2026-12-08): ticked by default, a click, Space and its key each
    /// flip it and ask the bar to preview it; only a changed box writes its line; Windows'
    /// accessibility pointers grey it out; a scheme of the person's own leaves it unticked.
    #[test]
    fn the_pointer_box_previews_and_writes_only_when_changed() {
        use crate::system_pointers::Facts;
        let f = font();
        let mut w = window();
        assert!(w.welcome.answers.pointers.on());
        assert!(!Answers::default().settings(config::DEFAULT_FILE).contains("\npointers ="), "untouched: no line");
        let mut c = kit::Controller::default();
        let r = w.layout.rect(Part::Pointers).unwrap();
        let (x, y) = (r.x + 4, r.y + r.h / 2);
        c.mouse_down(&mut w, x, y);
        assert!(c.mouse_up(&mut w, x, y).contains(&Effect::Activate(Part::Pointers)));
        assert_eq!(w.welcome.answers.pointers.setting, Some(false));
        assert!(w.welcome.answers.settings(config::DEFAULT_FILE).contains("pointers = no"));
        w.welcome.focus = Part::Pointers;
        assert_eq!(c.key(&mut w, Key::Space, Mods::default()), vec![Effect::Activate(Part::Pointers)]);
        // Ticked again: what the default gives on this PC anyway, so absent again, no line (the
        // review of 2026-12-08, 6), and a `pointers = no` the file had is taken away.
        assert_eq!(w.welcome.answers.pointers.setting, None);
        assert!(w.welcome.answers.pointers.on());
        let had = config::with_setting(config::DEFAULT_FILE, "pointers", "no");
        assert!(!w.welcome.answers.settings(&had).contains("\npointers ="));
        assert_eq!(c.access(&mut w, 'p'), vec![Effect::Activate(Part::Pointers)]);
        assert_eq!(w.welcome.answers.pointers.setting, Some(false));
        let access = Answers { pointers: properties::PointerChoice::new(None, Facts { accessibility: true, own_scheme: false }), ..Answers::default() };
        let mut w = WelcomeWindow::new(Welcome::new(access, Scale::whole(1)), &f);
        assert!(!w.welcome.enabled(Part::Pointers) && !w.tab_stops().contains(&Part::Pointers));
        assert!(c.access(&mut w, 'p').is_empty() && w.welcome.answers.pointers.setting.is_none());
        // A scheme of the person's own: unticked; ticked, their yes; unticked again, absent.
        let own = properties::PointerChoice::new(None, Facts { accessibility: false, own_scheme: true });
        assert!(!own.on());
        let mut w = WelcomeWindow::new(Welcome::new(Answers { pointers: own, ..Answers::default() }, Scale::whole(1)), &f);
        assert_eq!(c.access(&mut w, 'p'), vec![Effect::Activate(Part::Pointers)]);
        assert_eq!(w.welcome.answers.pointers.setting, Some(true));
        assert!(w.welcome.answers.settings(config::DEFAULT_FILE).contains("pointers = yes"));
        assert_eq!(c.access(&mut w, 'p'), vec![Effect::Activate(Part::Pointers)]);
        assert_eq!(w.welcome.answers.pointers.setting, None);
        assert!(ITS_KEYS.contains(&"pointers"), "the trial's X puts its line back");
    }

    /// The line about the desktop's exit shortcut (2026-12-06): a paragraph of its own under the
    /// note, only for a copy that has the shortcut, every line inside the window and above OK in
    /// each look's letters; the sizes offered are reckoned with it, so the window fits at every size
    /// listed whether it shows or not.
    #[test]
    fn the_exit_shortcut_line() {
        assert_eq!(EXIT_NOTE, "To return to the Windows taskbar at any time, use the Exit Bevel95 shortcut on your desktop.");
        for era in [Era::Win95, Era::Win2000] {
            let t = crate::theme::theme(era);
            let f = crate::text::stored(t.font_face, t.font_px, false).unwrap();
            let without = layout_with(&f, 4, false);
            let with = layout_with(&f, 4, true);
            let extra = dialog::wrap(&f, EXIT_NOTE, WIDTH - 2 * TEXT_X);
            assert!(!extra.is_empty() && extra.len() <= 2, "{era:?}: {extra:?}");
            assert_eq!(with.note.len(), without.note.len() + extra.len(), "{era:?}: its own paragraph");
            assert_eq!(with.note[without.note.len()..], extra[..]);
            assert_eq!(with.height, without.height + extra.len() as i32 * f.height);
            let ok = with.rect(Part::Ok).unwrap();
            assert!(with.note_y + with.note.len() as i32 * f.height < ok.y);
            for line in &with.note {
                assert!(TEXT_X + f.measure(line) <= WIDTH - TEXT_X, "{line}");
            }
            assert!(tallest_size(4).1 >= with.height + crate::luna::TALLER);
        }
        let plain = WelcomeWindow::new(Welcome::new(Answers::default(), Scale::whole(1)), &font());
        let with = WelcomeWindow::new(Welcome::new(Answers::default(), Scale::whole(1)).with_exit_shortcut(true), &font());
        assert!(!plain.welcome.exit_shortcut && with.layout.height > plain.layout.height);
    }
}
