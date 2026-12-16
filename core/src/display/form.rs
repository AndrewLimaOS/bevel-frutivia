//! Display Properties, the window the classic desktop's Properties opens: each look's own
//! Background page, drawn from its Windows' dialog template and checked against the Reference PCs'
//! captures (`vm/<pc>-truecolor-display-*`; survey.md, sections 1 and 2).
//!
//! - **95**: two list boxes side by side (Pattern, Wallpaper), Edit Pattern..., Browse..., Display:
//!   Tile and Center.
//! - **98** and **2000**: one list view of wallpapers with small pictures, Browse..., Pattern...
//!   (the Pattern window, `pattern`), and a Display (2000: Picture Display) list: Center, Tile,
//!   Stretch.
//!
//! The 404x448 window with OK, Cancel and Apply (grayed until something changes). It shows only
//! the tabs that work (the owner's decision, 2026-11-21: "Yes only show tabs that work"):
//! Background, and in 98 and 2000 Effects (`effects`: Bevel95's own desktop icons taken off and
//! put back, GitHub issue 18) while Bevel95's desktop is there; the tab strip keeps the
//! originals' tab metrics, so the two tabs stand where Background and Screen Saver stood. Browse...
//! chooses a person's own picture (the host opens Windows' file window); Edit Pattern... is grayed
//! for now (the Pattern Editor, a later step).

use crate::desktop_icons::System;
use crate::dialog::{self, OPTION_OFF, OPTION_ON, TitleButtons};
use crate::display::effects::{self, Effects};
use crate::display::saver::{self, SaverChoice, SaverPage};
use crate::screensaver::SaverEra;
use crate::display::{self, Choice, Show};
use crate::fb::{Framebuffer, Rect};
use crate::kit::{self, Effect, Key, Mods, Press};
use crate::properties::{group_box, tab};
use crate::scroll::ScrollBar;
use crate::text::{Font, Fonts};
use crate::display::settings;
use crate::theme::{Depth, Era, Theme, rgb};

/// The window's size, the same in all three.
pub const SIZE: (i32, i32) = (404, 448);
const TAB_X: i32 = 11;
const TAB_Y: i32 = 31;
const TAB_H: i32 = 18;
const TAB_PAD: i32 = 6;
/// The page's raised frame under the tabs.
const PAGE: Rect = Rect::new(9, 49, 386, 360);
const BUTTONS: [(Part, i32); 3] = [(Part::Ok, 158), (Part::Cancel, 239), (Part::Apply, 320)];
const BUTTONS_Y: i32 = 415;
/// Where the page's dialog template starts in the window.
pub(crate) const ORIGIN: (i32, i32) = (13, 51);
/// A list box's rows (95's lists, the Pattern window's) and a list view's (98's and 2000's).
pub(crate) const BOX_ROW: i32 = 13;
const VIEW_ROW: i32 = 17;
/// A drop-down list's rows when open.
const DROP_ROW: i32 = 13;

/// Dialog units (MS Sans Serif and Tahoma 8 at Small Fonts: 1.5 pixels across, 1.625 down,
/// rounded as Windows' MulDiv) to pixels, from `origin`.
pub(crate) fn du(origin: (i32, i32), x: i32, y: i32, w: i32, h: i32) -> Rect {
    let across = |v: i32| (v * 6 + 2) / 4;
    let down = |v: i32| (v * 13 + 4) / 8;
    Rect::new(origin.0 + across(x), origin.1 + down(y), across(w), down(h))
}

/// The window's pages, in tab order (only those that work: Background, and 98's and 2000's
/// Effects while Bevel95's desktop is there).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Background,
    /// The Screen Saver page (`saver`): the look's savers, Settings, Preview, the wait,
    /// and the opt-in registration. Second, where every Windows put it.
    ScreenSaver,
    Effects,
    /// XP's Desktop tab (the XP style's only page: `xp`).
    Desktop,
    /// The Settings tab (95, 98, 2000; 2026-12-12): the colour mode (`settings`), the last tab as in
    /// every one of them.
    Settings,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Background => "Background",
            Page::ScreenSaver => "Screen Saver",
            Page::Effects => "Effects",
            Page::Desktop => "Desktop",
            Page::Settings => "Settings",
        }
    }
}

mod xp;

/// Which list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Wallpaper,
    Pattern,
}

/// A scroll bar's parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    Up,
    Down,
    PageUp,
    PageDown,
    Thumb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    TitleHelp,
    TitleClose,
    Tab(usize),
    /// A list (one stop for the keyboard), a row of it ("(None)" is row 0), its scroll bar.
    List(Which),
    Row(Which, usize),
    Scroll(Which, Bar),
    /// 95's option buttons.
    Tile,
    Center,
    /// 98's Display and 2000's Picture Display list, and a row of it while open.
    ShowList,
    ShowRow(usize),
    Browse,
    EditPattern,
    /// 98's and 2000's Pattern... (opens the Pattern window).
    PatternButton,
    /// The Effects page: the list of desktop icons (one stop for the keyboard), an icon of it, its
    /// horizontal scroll bar (`Bar::Up` the left button, `Bar::Down` the right one).
    IconList,
    Icon(usize),
    IconScroll(Bar),
    /// "Hide Icon" / "Show Icon" (where the originals had Change Icon...), and "Show All" (where
    /// they had Default Icon).
    ToggleIcon,
    ShowAll,
    /// XP's Desktop tab: the Color button (grayed: Bevel95 has no colour of its own to choose) and
    /// Customize Desktop... (opens Desktop Items).
    ColorButton,
    CustomizeDesktop,
    /// The Settings tab's colours' list (one stop for the keyboard) and an entry of it while open
    /// (its number in `settings::MODES`).
    ColorList,
    ColorRow(usize),
    /// The Screen Saver page: the saver list (one stop for the keyboard) and a row of it while
    /// open, Settings... and Preview (the host starts the saver program), the wait field with
    /// its up-down buttons, and the opt-in registration check box.
    SaverList,
    SaverRow(usize),
    SaverSettings,
    SaverPreview,
    SaverWait,
    SaverWaitUp,
    SaverWaitDown,
    SaverRegister,
    Ok,
    Cancel,
    Apply,
}

impl Part {
    pub fn is_push_button(self) -> bool {
        matches!(
            self,
            Part::Browse
                | Part::EditPattern
                | Part::PatternButton
                | Part::ToggleIcon
                | Part::ShowAll
                | Part::ColorButton
                | Part::CustomizeDesktop
                | Part::SaverSettings
                | Part::SaverPreview
                | Part::Ok
                | Part::Cancel
                | Part::Apply
        )
    }
}

/// A list's place and rows: its outer rectangle (the sunken frame included), its row height, how
/// many rows, which is selected and which is the first shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct List {
    pub rect: Rect,
    pub row_h: i32,
    pub rows: usize,
    pub sel: usize,
    pub top: usize,
}

impl List {
    pub fn inside(&self) -> Rect {
        self.rect.inset(2, 2, 2, 2)
    }
    /// The rows that show whole.
    pub fn page(&self) -> usize {
        (self.inside().h / self.row_h).max(1) as usize
    }
    pub fn scroll(&self) -> Option<ScrollBar> {
        let i = self.inside();
        (self.rows > self.page()).then_some(ScrollBar { bar: Rect::new(i.right() - 16, i.y, 16, i.h), total: self.rows, page: self.page() })
    }
    /// Where the rows are drawn (the inside without the scroll bar).
    pub fn rows_rect(&self) -> Rect {
        let i = self.inside();
        if self.scroll().is_some() { Rect::new(i.x, i.y, i.w - 16, i.h) } else { i }
    }
    pub fn row_rect(&self, i: usize) -> Rect {
        let r = self.rows_rect();
        Rect::new(r.x, r.y + (i as i32 - self.top as i32) * self.row_h, r.w, self.row_h)
    }
    fn max_top(&self) -> usize {
        self.rows.saturating_sub(self.page())
    }
    pub fn set_top(&mut self, top: usize) {
        self.top = top.min(self.max_top());
    }
    /// Scrolls so that the selected row shows whole.
    pub fn show_sel(&mut self) {
        if self.sel < self.top {
            self.top = self.sel;
        } else if self.sel >= self.top + self.page() {
            self.top = self.sel + 1 - self.page();
        }
        self.set_top(self.top);
    }
    /// Moves the selection by `delta` rows (clamped); true if it moved.
    pub fn step(&mut self, delta: i32) -> bool {
        let to = (self.sel as i32 + delta).clamp(0, self.rows as i32 - 1) as usize;
        let moved = to != self.sel;
        self.sel = to;
        self.show_sel();
        moved
    }
    /// The parts of its scroll bar.
    pub fn scroll_parts(&self, which: Which) -> Vec<(Part, Rect)> {
        let Some(bar) = self.scroll() else { return Vec::new() };
        let r = bar.rects(self.top);
        vec![
            (Part::Scroll(which, Bar::Up), r.up),
            (Part::Scroll(which, Bar::Down), r.down),
            (Part::Scroll(which, Bar::Thumb), r.thumb),
            (Part::Scroll(which, Bar::PageUp), r.page_up),
            (Part::Scroll(which, Bar::PageDown), r.page_down),
        ]
    }
    /// The rows that show, each with its rectangle cut to the list.
    pub fn shown_rows(&self) -> Vec<(usize, Rect)> {
        let rows = self.rows_rect();
        (self.top..self.rows)
            .map(|i| (i, self.row_rect(i)))
            .take_while(|(_, r)| r.y < rows.bottom())
            .map(|(i, r)| (i, Rect::new(r.x, r.y, r.w, r.h.min(rows.bottom() - r.y))))
            .collect()
    }
    /// The next row after the selected one whose name starts with `ch` (Windows' lists).
    pub fn find(&self, names: &[String], ch: char) -> Option<usize> {
        let n = names.len();
        (1..=n).map(|k| (self.sel + k) % n).find(|&i| names[i].chars().next().is_some_and(|c| c.eq_ignore_ascii_case(&ch)))
    }
}

/// A list box as Windows drew one (95's lists, the Pattern window's): sunken, white, rows of
/// text 2 in, the selected row in the selection color across the list, the focus rectangle's dots
/// on it while the list has the keyboard.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_box(fb: &mut Framebuffer, theme: &Theme, font: &Font, list: &List, names: &[String], focused: bool, held: Option<Bar>, highlight: bool) {
    let c = &theme.colors;
    dialog::well(fb, list.rect, c);
    let rows = list.rows_rect();
    let mut area = Framebuffer::new(rows.w, rows.h, rgb(0xFFFFFF));
    for (i, name) in names.iter().enumerate() {
        let r = list.row_rect(i);
        let at = Rect::new(r.x - rows.x, r.y - rows.y, r.w, r.h);
        if at.bottom() <= 0 || at.y >= rows.h {
            continue;
        }
        let ink = if i == list.sel && highlight {
            area.fill(at, c.menu_highlight);
            c.menu_highlight_text
        } else {
            c.text
        };
        font.draw(&mut area, at.x + 2, at.y, name, ink);
        if i == list.sel && focused {
            focus_dots(&mut area, theme, at, (0, 0));
        }
    }
    fb.blit(&area, rows.x, rows.y);
    if let Some(bar) = list.scroll() {
        bar.paint_from(fb, c, list.top, held == Some(Bar::Up), held == Some(Bar::Down), (list.rect.x, list.rect.y));
    }
}

/// The focus rectangle on a selected row (Windows' DrawFocusRect over the selection color): every
/// other pixel of its edge inverted, those an odd number of pixels from `origin`, the list's inside's
/// corner (Windows lines the dots up with the list's window: the Reference PCs' lists).
pub(crate) fn focus_dots(fb: &mut Framebuffer, theme: &Theme, r: Rect, origin: (i32, i32)) {
    let reduced = theme.depth.reduced();
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let edge = x == r.x || y == r.y || x == r.right() - 1 || y == r.bottom() - 1;
            if !edge || x < 0 || y < 0 || x >= fb.width || y >= fb.height || (x - origin.0 + y - origin.1).rem_euclid(2) == 0 {
                continue;
            }
            let p = fb.get(x, y);
            fb.set(x, y, if reduced { crate::colors16::focus_dot(theme, p, true) } else { p ^ 0x00FF_FFFF });
        }
    }
}

/// The focus rectangle on a drop-down list's chosen entry (98's and 2000's Display lists on the
/// Reference PCs): from its corner every other pixel of its edge inverted, the others black.
pub(crate) fn combo_focus(fb: &mut Framebuffer, theme: &Theme, r: Rect) {
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let edge = x == r.x || y == r.y || x == r.right() - 1 || y == r.bottom() - 1;
            if !edge || x < 0 || y < 0 || x >= fb.width || y >= fb.height {
                continue;
            }
            let p = fb.get(x, y);
            let on = (x - r.x + y - r.y) % 2 == 0;
            let dot = if theme.depth.reduced() { crate::colors16::focus_dot(theme, p, true) } else { p ^ 0x00FF_FFFF };
            fb.set(x, y, if on { dot } else { 0xFF00_0000 });
        }
    }
}

/// The font of the pages' dialog templates ("MS Shell Dlg"): MS Sans Serif in all three, also in
/// Windows 2000, whose own windows (Taskbar Properties) use Tahoma (the Reference PC's capture).
fn dialog_font<'a>(era: Era, fonts: &'a Fonts) -> &'a Font {
    if era == Era::Win2000 { crate::text::ms_sans_serif() } else { fonts.regular }
}

/// The small pictures of 98's and 2000's wallpaper list (16x16 RGB, on the list's white).
struct Small {
    plain: &'static [u8],
    selected: &'static [u8],
}

const NONE_98: Small = Small {
    plain: crate::art::bytes("display/none", crate::art::Look::Win98),
    selected: crate::art::bytes("display/none-selected", crate::art::Look::Win98),
};
const BITMAP_98: Small = Small {
    plain: crate::art::bytes("display/bitmap", crate::art::Look::Win98),
    selected: crate::art::bytes("display/bitmap-selected", crate::art::Look::Win98),
};
const NONE_2000: Small = Small {
    plain: crate::art::bytes("display/none", crate::art::Look::Win2000),
    selected: crate::art::bytes("display/none-selected", crate::art::Look::Win2000),
};
const BITMAP_2000: Small = Small {
    plain: crate::art::bytes("display/bitmap", crate::art::Look::Win2000),
    selected: crate::art::bytes("display/bitmap-selected", crate::art::Look::Win2000),
};

/// A picture file's (a JPEG of Windows 2000's; a person's own JPEG, PNG or GIF).
const PICTURE_98: Small = Small {
    plain: crate::art::bytes("display/picture", crate::art::Look::Win98),
    selected: crate::art::bytes("display/picture-selected", crate::art::Look::Win98),
};
const PICTURE_2000: Small = Small {
    plain: crate::art::bytes("display/picture", crate::art::Look::Win2000),
    selected: crate::art::bytes("display/picture-selected", crate::art::Look::Win2000),
};

/// What an entry of the wallpaper list is, for its small picture (98, 2000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    None,
    Bitmap,
    Picture,
}

/// The wallpaper list's entries in Windows' order: "(None)" first, then the look's own by name
/// without case, and the person's own pictures `own` (by their names without the ending): in 98
/// at the end, in the order they came, as Windows 98 added a picture chosen with Browse... (the
/// Reference PC's capture `win98-truecolor-display-bg-browsed-jpg1024-center`: "Windows 98
/// wallpaper" after "Windows98"); in 2000 the same (PROVISIONAL: nothing browsed was captured
/// there); in 95 by name among the look's own (PROVISIONAL: nothing browsed was captured there;
/// its list was a plain sorted list box). Each with its value (None for "(None)", else a name of
/// the look's or a file's path) and kind.
fn wallpaper_entries(era: Era, own: &[String]) -> Vec<(String, Option<String>, Kind)> {
    let mut list: Vec<(String, Option<String>, Kind)> = display::wallpapers(era)
        .into_iter()
        .map(|w| (w.name.to_string(), Some(w.name.to_string()), if w.is_jpeg() { Kind::Picture } else { Kind::Bitmap }))
        .collect();
    let mut added = Vec::new();
    for path in own {
        let ending = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        let kind = if matches!(ending.as_str(), "bmp" | "dib") { Kind::Bitmap } else { Kind::Picture };
        added.push((display::own_name(path).to_string(), Some(path.clone()), kind));
    }
    list.extend(added);
    if era == Era::Win95 {
        // Stable: of two entries of the same name, the look's own comes first.
        list.sort_by(|a, b| display::windows_order(&a.0, &b.0));
    }
    std::iter::once((NONE.to_string(), None, Kind::None)).chain(list).collect()
}

fn small_picture(theme: &Theme, rgb_bytes: &[u8]) -> crate::fb::Icon {
    let pixels = rgb_bytes.chunks(3).map(|p| 0xFF00_0000 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])).collect();
    let icon = crate::fb::Icon { width: 16, height: 16, pixels };
    crate::colors16::shown(theme, &icon).into_owned()
}

/// Display Properties' state: the look, what the page shows and what is in effect, the lists.
#[derive(Clone, Debug)]
pub struct DisplayProperties {
    pub era: Era,
    /// What the page shows (the person's choice so far).
    pub shown: Choice,
    /// What is in effect (OK and Apply put `shown` into effect; Apply grays until they differ).
    pub applied: Choice,
    pub focus: Part,
    pub pressed: Option<Part>,
    pub show_keys: bool,
    pub page: usize,
    pub pages: Vec<Page>,
    pub(crate) wallpapers: List,
    pub(crate) patterns: Option<List>,
    /// The Display list open, with the highlighted row.
    pub drop: Option<usize>,
    /// Where the window's left and top edges are on the screen.
    pub screen: (i32, i32),
    wallpaper_names: Vec<String>,
    /// Each wallpaper entry's value (None for "(None)") and kind, beside its name.
    wallpaper_values: Vec<Option<String>>,
    wallpaper_kinds: Vec<Kind>,
    /// The person's own pictures in the list: the look's choice when the window opened, and each
    /// chosen with Browse... in this opening (PROVISIONAL: not measured how long Windows kept one).
    own: Vec<String>,
    /// The picture read for the monitor (a JPEG, a person's own), by what it is: its small copies
    /// (`display::monitor_layer`), one for each way of showing in `Show::ALL`'s order, made once
    /// when it came; the picture itself is not kept (a photo may be large).
    read: Option<(display::PictureId, Vec<display::Picture>)>,
    /// The small copy of one of the look's own BMPs the monitor shows, made once per wallpaper and
    /// way of showing (not at every paint).
    bmp_layer: std::cell::RefCell<Option<((&'static str, Show), display::Picture)>>,
    pattern_names: Vec<String>,
    /// The Effects page (98, 2000), while Bevel95's desktop is there (`set_icons`); under the XP
    /// style the state of Desktop Items' tick boxes (`set_xp_icons`; no Effects page).
    pub effects: Option<Effects>,
    /// XP's Display Properties (the XP style): the Desktop tab alone (`xp.rs`), XP's own list
    /// ((None), Bliss, the person's own picture), kept in background.txt's "xp" lines.
    pub xp: bool,
    /// Under XP: Bevel95's own icons whose program file is missing (Desktop Items grays their box).
    pub xp_missing: Vec<System>,
    /// The Settings tab (`set_colors`): the colour mode the page shows, the one in effect, its list
    /// open with the highlighted entry, the screen's size in pixels ("800 by 600 pixels").
    pub colors: Depth,
    pub colors_applied: Depth,
    pub color_drop: Option<usize>,
    pub screen_size: (i32, i32),
    /// The Screen Saver page, once the host hands it the choice in effect
    /// (`set_saver_page`); its tab stands after Background/Desktop.
    pub saver: Option<SaverPage>,
}

const NONE: &str = "(None)";

/// What Desktop Items opens on: each icon with whether it shows once applied, and the icons whose
/// program file is missing.
pub type XpItems = (Vec<(System, bool)>, Vec<System>);

impl DisplayProperties {
    /// The window as it opens, showing what is in effect for `era`.
    pub fn new(era: Era, applied: Choice) -> DisplayProperties {
        let own: Vec<String> = applied.own().map(str::to_string).into_iter().collect();
        let entries = wallpaper_entries(era, &own);
        let wallpaper_names: Vec<String> = entries.iter().map(|e| e.0.clone()).collect();
        let wallpaper_values: Vec<Option<String>> = entries.iter().map(|e| e.1.clone()).collect();
        let wallpaper_kinds: Vec<Kind> = entries.iter().map(|e| e.2).collect();
        let pattern_names: Vec<String> =
            std::iter::once(NONE.to_string()).chain(display::patterns(era).iter().map(|p| p.name.to_string())).collect();
        let o = ORIGIN;
        let wall_rect = match era {
            Era::Win95 => du(o, 135, 130, 103, 42),
            Era::Win98 => du(o, 14, 144, 166, 59),
            Era::Win2000 => du(o, 7, 141, 181, 70),
        };
        let row_h = if era == Era::Win95 { BOX_ROW } else { VIEW_ROW };
        let wallpapers = List { rect: wall_rect, row_h, rows: wallpaper_names.len(), sel: 0, top: 0 };
        let patterns =
            (era == Era::Win95).then(|| List { rect: du(o, 13, 130, 103, 42), row_h: BOX_ROW, rows: pattern_names.len(), sel: 0, top: 0 });
        let mut d = DisplayProperties {
            era,
            shown: applied.clone(),
            applied,
            // 95 opened with the keyboard in its Pattern list, 98 and 2000 in the wallpaper list.
            focus: if era == Era::Win95 { Part::List(Which::Pattern) } else { Part::List(Which::Wallpaper) },
            pressed: None,
            show_keys: false,
            page: 0,
            pages: vec![Page::Background],
            wallpapers,
            patterns,
            drop: None,
            screen: (0, 0),
            wallpaper_names,
            wallpaper_values,
            wallpaper_kinds,
            own,
            read: None,
            bmp_layer: std::cell::RefCell::new(None),
            pattern_names,
            effects: None,
            xp: false,
            xp_missing: Vec::new(),
            colors: Depth::TrueColor,
            colors_applied: Depth::TrueColor,
            color_drop: None,
            screen_size: (800, 600),
            saver: None,
        };
        d.sync_lists();
        d.applied = d.shown.clone();
        d
    }

    /// XP's Display Properties as it opens, showing what is in effect under the XP style: the
    /// Desktop tab alone (XP's other tabs are not built), its Background list (None), Bliss and the
    /// person's own picture.
    pub fn new_xp(applied: Choice) -> DisplayProperties {
        let mut d = DisplayProperties::new(Era::Win2000, Choice::plain());
        d.xp = true;
        d.pages = vec![Page::Desktop];
        d.patterns = None;
        d.wallpapers = List { rect: xp::LIST, row_h: xp::ROW, rows: 0, sel: 0, top: 0 };
        d.own = applied.own().map(str::to_string).into_iter().collect();
        d.fill_wallpapers();
        d.focus = Part::List(Which::Wallpaper);
        d.shown = applied;
        d.shown.pattern = None;
        d.sync_lists();
        d.applied = d.shown.clone();
        d
    }

    /// Desktop Items' state under XP: Bevel95's own icons of the XP desktop `icons` (in its order),
    /// each with whether it shows now and whether its program file is there.
    pub fn set_xp_icons(&mut self, icons: Vec<(System, bool, bool)>) {
        self.xp_missing = icons.iter().filter(|i| !i.2).map(|i| i.0).collect();
        self.effects = Some(Effects::new(self.era, icons.into_iter().map(|(s, shown, _)| (s, shown)).collect()));
    }

    /// What Desktop Items opens on: the page's choice so far (each icon with whether it shows once
    /// applied) and the icons whose program file is missing. `None` without Bevel95's XP desktop.
    pub fn xp_items(&self) -> Option<XpItems> {
        let e = self.effects.as_ref().filter(|_| self.xp)?;
        Some((e.icons.iter().copied().zip(e.shown.iter().copied()).collect(), self.xp_missing.clone()))
    }

    /// Desktop Items' OK: its boxes as the page's choice (nothing changes on the desktop before
    /// Apply or OK here).
    pub fn take_xp_items(&mut self, shown: &[(System, bool)]) {
        if let Some(e) = self.effects.as_mut() {
            for &(s, on) in shown {
                if let Some(i) = e.icons.iter().position(|&x| x == s) {
                    e.shown[i] = on;
                }
            }
        }
    }

    /// Adds the Effects page (98 and 2000; 95 had none) for Bevel95's own desktop icons `icons`
    /// (those its desktop can show, in its order), each with whether it shows now.
    pub fn set_icons(&mut self, icons: Vec<(System, bool)>) {
        if self.era == Era::Win95 {
            return;
        }
        self.effects = Some(Effects::new(self.era, icons));
        if !self.pages.contains(&Page::Effects) {
            // After Background and Screen Saver, before Settings (the last tab).
            let at = if self.pages.contains(&Page::ScreenSaver) { 2 } else { 1 };
            self.pages.insert(at, Page::Effects);
        }
    }

    /// Adds the Settings tab (95, 98, 2000; not XP's window) showing colour mode `now`, the one in
    /// effect.
    pub fn set_colors(&mut self, now: Depth) {
        if self.xp {
            return;
        }
        (self.colors, self.colors_applied) = (now, now);
        if !self.pages.contains(&Page::Settings) {
            self.pages.push(Page::Settings);
        }
    }

    /// Adds the Screen Saver page for `era` (the look's generation) showing `choice`,
    /// what is in effect: after Background (XP: after Desktop), before Effects and
    /// Settings. The host reads screensaver.txt and hands the choice in.
    pub fn set_saver_page(&mut self, era: SaverEra, choice: SaverChoice) {
        self.saver = Some(SaverPage::new(era, choice));
        if !self.pages.contains(&Page::ScreenSaver) {
            self.pages.insert(1, Page::ScreenSaver);
        }
    }

    /// OK or Apply on the Screen Saver page: the choice now in effect and whether its
    /// registration part changed (the host then plans and writes the registry, behind
    /// its confirmation), or `None` when the page shows what is already in effect.
    pub fn apply_saver(&mut self) -> Option<(SaverChoice, bool)> {
        let page = self.saver.as_mut()?;
        if !page.changed() {
            return None;
        }
        let registration = page.registration_changed();
        Some((page.apply(), registration))
    }

    /// Where the Screen Saver page's preview lives, in the window's 1x pixels: the
    /// monitor's screen. The host puts the preview child window (`screensaver /p`)
    /// exactly there, scaled as the window is scaled.
    pub fn saver_preview_rect(&self) -> Rect {
        if self.xp {
            let s = xp::SCREEN;
            return Rect::new(xp::MONITOR.0 + s.x, xp::MONITOR.1 + s.y, s.w, s.h);
        }
        let (mx, my) = self.monitor_at();
        let s = display::MONITOR_SCREEN;
        Rect::new(mx + s.x, my + s.y, s.w, s.h)
    }

    /// The Settings tab's list's entries, in the look's words.
    pub fn color_choices(&self) -> Vec<&'static str> {
        settings::MODES.iter().map(|&d| settings::mode_name(self.era, d)).collect()
    }

    /// The entry of the colours' list that shows the mode chosen on the page.
    fn color_at(&self) -> usize {
        settings::MODES.iter().position(|&d| d == self.colors).unwrap_or(settings::MODES.len() - 1)
    }

    /// Entry `i` of the colours' list chosen on the page (nothing changes before OK or Apply). True
    /// if it is another mode.
    pub fn choose_color(&mut self, i: usize) -> bool {
        let Some(&d) = settings::MODES.get(i) else { return false };
        let changed = d != self.colors;
        self.colors = d;
        changed
    }

    /// OK or Apply on the Settings tab: the colour mode to put into effect, if it changed.
    pub fn apply_colors(&mut self) -> Option<Depth> {
        (self.colors != self.colors_applied).then(|| {
            self.colors_applied = self.colors;
            self.colors
        })
    }

    /// The page shown.
    pub fn current_page(&self) -> Page {
        self.pages.get(self.page).copied().unwrap_or(Page::Background)
    }

    /// The Effects page's list's place.
    fn icon_list(&self) -> Rect {
        effects::layout(self.era).list
    }

    /// The Effects page's icons that change with OK or Apply (put back, taken off), now taken as
    /// applied.
    pub fn apply_icons(&mut self) -> (Vec<System>, Vec<System>) {
        let Some(e) = self.effects.as_mut() else { return (Vec::new(), Vec::new()) };
        let changes = e.changes();
        e.applied_now();
        changes
    }

    /// The Background page shows something else than what is in effect.
    pub fn background_changed(&self) -> bool {
        self.shown != self.applied
    }

    /// The Effects page's first button or a double click on an icon: it is taken off or put back
    /// on the page (nothing changes on the desktop before Apply or OK).
    pub fn toggle_icon(&mut self) -> bool {
        self.effects.as_mut().is_some_and(Effects::toggle)
    }

    /// Show All: every icon on the page shown.
    pub fn show_all_icons(&mut self) -> bool {
        self.effects.as_mut().is_some_and(Effects::show_all)
    }

    /// Selects icon `i` of the Effects page's list and scrolls it into view.
    pub fn select_icon(&mut self, i: usize) {
        let list = self.icon_list();
        if let Some(e) = self.effects.as_mut() {
            e.select(list, i);
        }
    }

    /// Scrolls the Effects page's list by `dx` pixels.
    pub fn scroll_icons(&mut self, dx: i32) {
        let list = self.icon_list();
        if let Some(e) = self.effects.as_mut() {
            e.set_left(list, e.left + dx);
        }
    }

    /// The window's title.
    pub fn title(&self) -> &'static str {
        "Display Properties"
    }

    /// Selects in the lists what `shown` says (a name the look does not have selects "(None)").
    fn sync_lists(&mut self) {
        let era = self.era;
        // A person's own picture not yet in the list comes in; a name the look lacks is "(None)".
        if let Some(path) = self.shown.own().map(str::to_string)
            && !self.own.contains(&path)
        {
            self.own.push(path);
            self.fill_wallpapers();
        }
        let w = match self.shown.own() {
            Some(path) => Some(path.to_string()),
            None if self.xp => self.shown.wallpaper.clone().filter(|v| v == display::BLISS),
            None => self.shown.wallpaper_in(era).map(|w| w.name.to_string()),
        };
        self.wallpapers.sel = w.as_ref().and_then(|v| self.wallpaper_values.iter().position(|x| x.as_ref() == Some(v))).unwrap_or(0);
        self.wallpapers.show_sel();
        let p = self.shown.pattern_in(era).map(|p| p.name);
        let psel = p.and_then(|n| self.pattern_names.iter().position(|x| x == n)).unwrap_or(0);
        if let Some(list) = self.patterns.as_mut() {
            list.sel = psel;
            list.show_sel();
        }
        self.shown.wallpaper = w;
        self.shown.pattern = p.map(str::to_string);
        if era == Era::Win95 && self.shown.show == Show::Stretch {
            self.shown.show = Show::Center;
        }
    }

    /// Makes the wallpaper list's entries again (a person's own picture came in), keeping the
    /// selected entry by its value.
    fn fill_wallpapers(&mut self) {
        let selected = self.wallpaper_values.get(self.wallpapers.sel).cloned().flatten();
        let entries = if self.xp { xp::entries(&self.own) } else { wallpaper_entries(self.era, &self.own) };
        self.wallpaper_names = entries.iter().map(|e| e.0.clone()).collect();
        self.wallpaper_values = entries.iter().map(|e| e.1.clone()).collect();
        self.wallpaper_kinds = entries.iter().map(|e| e.2).collect();
        self.wallpapers.rows = self.wallpaper_names.len();
        self.wallpapers.sel = selected.and_then(|v| self.wallpaper_values.iter().position(|x| x.as_ref() == Some(&v))).unwrap_or(0);
        self.wallpapers.show_sel();
    }

    /// A person's own picture that was read and can be shown (Browse...): it comes into the list
    /// where Windows' order puts it, selected, and becomes the page's choice.
    pub fn add_own(&mut self, path: &str) {
        if !display::is_own(path) {
            return;
        }
        self.shown.wallpaper = Some(path.to_string());
        self.sync_lists();
    }

    /// The picture the monitor needs read (a JPEG of Windows', a person's own), if any.
    pub fn to_read(&self) -> Option<display::PictureId> {
        self.shown.to_read(self.era)
    }

    /// A picture read for the monitor (`None`: it cannot be shown; the monitor shows the ground):
    /// its small copies are made now, for every way of showing, and the picture is not kept.
    pub fn set_read(&mut self, id: display::PictureId, picture: Option<std::sync::Arc<display::Picture>>) {
        let era = self.era;
        let xp = self.xp;
        self.read = picture.map(|p| {
            (id, Show::ALL.iter().map(|&show| if xp { xp::monitor_layer(&p, show) } else { display::monitor_layer(era, &p, show) }).collect())
        });
    }

    /// The picture whose small copies the monitor holds, by what it is.
    pub fn read_id(&self) -> Option<&display::PictureId> {
        self.read.as_ref().map(|(id, _)| id)
    }

    /// The small copy of the picture read for what the page shows now, if it has come.
    fn read_now(&self) -> Option<&display::Picture> {
        let want = self.to_read()?;
        let at = Show::ALL.iter().position(|&s| s == self.shown.show)?;
        self.read.as_ref().filter(|(id, _)| *id == want).and_then(|(_, layers)| layers.get(at))
    }

    /// Paints the monitor showing what the page shows: a picture read by its small copy made when
    /// it came, one of the look's own BMPs by its small copy made once per wallpaper and way of
    /// showing.
    fn paint_monitor(&self, fb: &mut Framebuffer, theme: &Theme, x: i32, y: i32) {
        if self.xp {
            self.paint_xp_monitor(fb, x, y);
            return;
        }
        if self.to_read().is_some() {
            display::paint_monitor_layer(fb, theme, x, y, &self.shown, self.read_now());
            return;
        }
        let Some(w) = self.shown.wallpaper_in(self.era) else {
            display::paint_monitor_layer(fb, theme, x, y, &self.shown, None);
            return;
        };
        let key = (w.name, self.shown.show);
        let mut cache = self.bmp_layer.borrow_mut();
        if cache.as_ref().map(|(k, _)| *k) != Some(key) {
            *cache = w.picture().map(|p| (key, display::monitor_layer(self.era, &p, key.1)));
        }
        display::paint_monitor_layer(fb, theme, x, y, &self.shown, cache.as_ref().map(|(_, layer)| layer));
    }

    /// Whether the monitor has the picture it needs read (or needs none).
    pub fn has_read(&self, id: &display::PictureId) -> bool {
        self.read.as_ref().is_some_and(|(i, _)| i == id)
    }

    /// Apply is usable once a page shows something else than what is in effect.
    pub fn changed(&self) -> bool {
        self.background_changed()
            || self.effects.as_ref().is_some_and(Effects::changed)
            || self.colors != self.colors_applied
            || self.saver.as_ref().is_some_and(SaverPage::changed)
    }

    /// OK or Apply: what the Background page shows is now in effect; returned for the host to save
    /// and show (the Effects page's part: `apply_icons`).
    pub fn apply(&mut self) -> Choice {
        self.applied = self.shown.clone();
        self.applied.clone()
    }

    /// Shows `choice` on the page as if chosen there (tests, the owner's sheet).
    pub fn set_shown(&mut self, choice: Choice) {
        self.shown = choice;
        self.sync_lists();
    }

    /// The Pattern window's OK: the pattern chosen there (`None`: none).
    pub fn set_pattern(&mut self, name: Option<String>) {
        self.shown.pattern = name;
        self.sync_lists();
    }

    fn list(&self, which: Which) -> Option<&List> {
        match which {
            Which::Wallpaper => Some(&self.wallpapers),
            Which::Pattern => self.patterns.as_ref(),
        }
    }

    fn list_mut(&mut self, which: Which) -> Option<&mut List> {
        match which {
            Which::Wallpaper => Some(&mut self.wallpapers),
            Which::Pattern => self.patterns.as_mut(),
        }
    }

    fn names(&self, which: Which) -> &[String] {
        match which {
            Which::Wallpaper => &self.wallpaper_names,
            Which::Pattern => &self.pattern_names,
        }
    }

    /// The row selected in a list.
    pub fn selected(&self, which: Which) -> Option<usize> {
        self.list(which).map(|l| l.sel)
    }

    /// The first row shown of a list.
    pub fn top(&self, which: Which) -> Option<usize> {
        self.list(which).map(|l| l.top)
    }

    /// The selection of a list changed: the page's choice follows at once (Windows' monitor
    /// shows it before Apply).
    fn take_selection(&mut self, which: Which) {
        let Some(list) = self.list(which) else { return };
        let sel = list.sel;
        match which {
            Which::Wallpaper => self.shown.wallpaper = self.wallpaper_values.get(sel).cloned().flatten(),
            Which::Pattern => self.shown.pattern = (sel > 0).then(|| self.pattern_names[sel].clone()),
        }
    }

    pub fn enabled(&self, part: Part) -> bool {
        match part {
            // A later step: the Pattern Editor.
            Part::EditPattern => false,
            Part::Apply => self.changed(),
            // 98 and 2000 gray Pattern... whenever a wallpaper is tiled or stretched.
            Part::PatternButton => self.shown.wallpaper.is_none() || self.shown.show == Show::Center,
            // Grayed (showing Center) while no wallpaper is chosen.
            Part::ShowList | Part::ShowRow(_) => self.shown.wallpaper.is_some(),
            Part::ToggleIcon | Part::IconList => self.effects.as_ref().is_some_and(|e| !e.icons.is_empty()),
            // Show All: while an icon is taken off on the page.
            Part::ShowAll => self.effects.as_ref().is_some_and(Effects::any_hidden),
            // XP's Color: Bevel95 keeps XP's desktop colour (grayed, showing it).
            Part::ColorButton => false,
            // Desktop Items: while Bevel95's XP desktop is there (it holds the icons).
            Part::CustomizeDesktop => self.xp && self.effects.is_some(),
            // The Screen Saver page's controls (grayed at "(None)": `saver::enabled`).
            Part::SaverList | Part::SaverRow(_) | Part::SaverSettings | Part::SaverPreview | Part::SaverWait
            | Part::SaverWaitUp | Part::SaverWaitDown | Part::SaverRegister => {
                self.saver.as_ref().is_some_and(|page| saver::enabled(page, part))
            }
            _ => true,
        }
    }

    /// The Display list's entries (98, 2000).
    pub fn show_choices(&self) -> &'static [Show] {
        Show::offered(self.era)
    }

    /// What the Display list shows: the way chosen, Center while no wallpaper is chosen.
    fn show_text(&self) -> &'static str {
        if self.shown.wallpaper.is_none() { Show::Center.label() } else { self.shown.show.label() }
    }

    pub fn tab_stops(&self) -> Vec<Part> {
        let mut stops = vec![Part::Tab(self.page)];
        if self.current_page() == Page::ScreenSaver {
            stops.extend([
                Part::SaverList,
                Part::SaverSettings,
                Part::SaverPreview,
                Part::SaverWait,
                Part::SaverRegister,
                Part::Ok,
                Part::Cancel,
                Part::Apply,
            ]);
            stops.retain(|&p| self.enabled(p));
            return stops;
        }
        if self.xp {
            // XP's template order: the list, Browse..., Position, Color, Customize Desktop...
            stops.extend([Part::List(Which::Wallpaper), Part::Browse, Part::ShowList, Part::ColorButton, Part::CustomizeDesktop]);
            stops.extend([Part::Ok, Part::Cancel, Part::Apply]);
            stops.retain(|&p| self.enabled(p));
            return stops;
        }
        if self.current_page() == Page::Effects {
            stops.extend([Part::IconList, Part::ToggleIcon, Part::ShowAll, Part::Ok, Part::Cancel, Part::Apply]);
            stops.retain(|&p| self.enabled(p));
            return stops;
        }
        if self.current_page() == Page::Settings {
            // Everything else on the page is grayed: no stop.
            stops.extend([Part::ColorList, Part::Ok, Part::Cancel, Part::Apply]);
            stops.retain(|&p| self.enabled(p));
            return stops;
        }
        match self.era {
            Era::Win95 => {
                stops.extend([Part::List(Which::Pattern), Part::EditPattern, Part::List(Which::Wallpaper), Part::Browse]);
                stops.push(if self.shown.show == Show::Tile { Part::Tile } else { Part::Center });
            }
            Era::Win98 => stops.extend([Part::List(Which::Wallpaper), Part::Browse, Part::PatternButton, Part::ShowList]),
            Era::Win2000 => stops.extend([Part::List(Which::Wallpaper), Part::Browse, Part::ShowList, Part::PatternButton]),
        }
        stops.extend([Part::Ok, Part::Cancel, Part::Apply]);
        stops.retain(|&p| self.enabled(p));
        stops
    }

    /// The button Enter carries out: the focused push button, else OK.
    pub fn default_button(&self) -> Part {
        if self.focus.is_push_button() { self.focus } else { Part::Ok }
    }

    /// The part an access key reaches (Alt+letter, or a letter outside the lists).
    pub fn access_key(&self, ch: char) -> Option<Part> {
        let ch = ch.to_ascii_lowercase();
        if self.current_page() == Page::ScreenSaver {
            // "&Screen saver:", "S&ettings...", "&Preview", "&Wait:",
            // "&Use as my Windows screen saver", "&Apply".
            let part = match ch {
                's' => Part::SaverList,
                'e' => Part::SaverSettings,
                'p' => Part::SaverPreview,
                'w' => Part::SaverWait,
                'u' => Part::SaverRegister,
                'a' => Part::Apply,
                _ => return None,
            };
            return self.enabled(part).then_some(part);
        }
        if self.xp {
            // "Bac&kground:", "&Browse...", "&Position:", "&Color:", "Customize &Desktop...",
            // "&Apply" (the template's own letters).
            let part = match ch {
                'k' => Part::List(Which::Wallpaper),
                'b' => Part::Browse,
                'p' => Part::ShowList,
                'c' => Part::ColorButton,
                'd' => Part::CustomizeDesktop,
                'a' => Part::Apply,
                _ => return None,
            };
            return self.enabled(part).then_some(part);
        }
        if self.current_page() == Page::Effects {
            // "&Desktop icons", "Hide I&con" / "Show I&con", "Sh&ow All", "&Apply" (the grayed
            // boxes' keys do nothing).
            let part = match ch {
                'd' => Part::IconList,
                'c' => Part::ToggleIcon,
                'o' => Part::ShowAll,
                'a' => Part::Apply,
                _ => return None,
            };
            return self.enabled(part).then_some(part);
        }
        if self.current_page() == Page::Settings {
            // "&Colors" (2000), "&Color palette" (95); 98's "Colors" has no key; "&Apply". The grayed
            // controls' keys do nothing.
            let part = match (self.era, ch) {
                (Era::Win95 | Era::Win2000, 'c') => Part::ColorList,
                (_, 'a') => Part::Apply,
                _ => return None,
            };
            return self.enabled(part).then_some(part);
        }
        let on = if self.shown.show == Show::Tile { Part::Tile } else { Part::Center };
        let part = match (self.era, ch) {
            (Era::Win95, 'p') => Part::List(Which::Pattern),
            (Era::Win95, 'e') => Part::EditPattern,
            (Era::Win95, 'w') => Part::List(Which::Wallpaper),
            (Era::Win95, 'd') => on,
            (Era::Win95, 't') => Part::Tile,
            (Era::Win95, 'c') => Part::Center,
            (_, 'b') => Part::Browse,
            (Era::Win98 | Era::Win2000, 's') => Part::List(Which::Wallpaper),
            (Era::Win98 | Era::Win2000, 'p') => Part::PatternButton,
            (Era::Win98 | Era::Win2000, 'd') => Part::ShowList,
            _ => return None,
        };
        self.enabled(part).then_some(part)
    }

    /// Carries out a choice on the page; true if what it shows changed.
    pub fn choose(&mut self, part: Part) -> bool {
        match part {
            Part::Tile | Part::Center => {
                let show = if part == Part::Tile { Show::Tile } else { Show::Center };
                let changed = self.shown.show != show;
                self.shown.show = show;
                changed
            }
            Part::ShowRow(i) => {
                if !self.enabled(Part::ShowList) {
                    return false;
                }
                let Some(&show) = self.show_choices().get(i) else { return false };
                let changed = self.shown.show != show;
                self.shown.show = show;
                changed
            }
            Part::SaverRow(i) => self.saver.as_mut().is_some_and(|page| page.choose_row(i)),
            Part::Row(which, i) => {
                let Some(list) = self.list_mut(which) else { return false };
                if i >= list.rows {
                    return false;
                }
                list.sel = i;
                list.show_sel();
                self.take_selection(which);
                true
            }
            _ => false,
        }
    }

    /// Moves a list's selection (keys); the choice follows.
    pub fn step(&mut self, which: Which, delta: i32) {
        if let Some(list) = self.list_mut(which)
            && list.step(delta)
        {
            self.take_selection(which);
        }
    }

    /// Scrolls a list by `delta` rows without moving its selection.
    pub fn scroll(&mut self, which: Which, delta: i32) {
        if let Some(list) = self.list_mut(which) {
            let top = (list.top as i32 + delta).max(0) as usize;
            list.set_top(top);
        }
    }

    pub fn show_page(&mut self, i: usize) {
        if i < self.pages.len() {
            self.page = i;
        }
    }

    /// The Display list's field (closed).
    fn show_field(&self) -> Rect {
        if self.xp {
            return xp::POSITION;
        }
        let o = ORIGIN;
        let r = if self.era == Era::Win2000 { du(o, 195, 174, 50, 40) } else { du(o, 187, 191, 50, 40) };
        Rect::new(r.x, r.y, r.w, 21)
    }

    fn drop_frame(&self) -> Option<Rect> {
        self.drop?;
        let f = self.show_field();
        Some(Rect::new(f.x, f.bottom(), f.w, self.show_choices().len() as i32 * DROP_ROW + 2))
    }

    fn monitor_at(&self) -> (i32, i32) {
        let o = ORIGIN;
        let r = if self.era == Era::Win2000 { du(o, 63, 7, 125, 107) } else { du(o, 63, 4, 125, 107) };
        (r.x + 2, r.y + 2)
    }

    fn tabs(&self, font: &Font) -> Vec<Rect> {
        let mut x = TAB_X;
        self.pages
            .iter()
            .map(|p| {
                let w = font.measure(p.title()) + 2 * TAB_PAD;
                let r = Rect::new(x, TAB_Y, w, TAB_H);
                x += w;
                r
            })
            .collect()
    }

    /// Every part with its rectangle, the topmost first.
    pub fn parts(&self, fonts: &Fonts) -> Vec<(Part, Rect)> {
        if self.xp {
            return self.xp_parts(fonts);
        }
        let o = ORIGIN;
        let font = dialog_font(self.era, fonts);
        let mut parts: Vec<(Part, Rect)> = Vec::new();
        if self.current_page() == Page::Settings {
            // The open list lies over everything under it: its rows first. The grayed controls take
            // no clicks.
            if self.color_drop.is_some() {
                let frame = settings::drop_frame(self.era);
                for i in 0..settings::MODES.len() {
                    parts.push((Part::ColorRow(i), Rect::new(frame.x + 1, frame.y + 1 + i as i32 * DROP_ROW, frame.w - 2, DROP_ROW)));
                }
            }
            let (help, close) = dialog::title_button_rects(SIZE.0);
            parts.extend([(Part::TitleHelp, help), (Part::TitleClose, close)]);
            for (i, t) in self.tabs(font).into_iter().enumerate() {
                let r = if i == self.page { Rect::new(t.x - 2, t.y - 2, t.w + 4, t.h + 2) } else { t };
                parts.push((Part::Tab(i), r));
            }
            parts.push((Part::ColorList, settings::layout(self.era).field));
            for (part, x) in BUTTONS {
                parts.push((part, Rect::new(x, BUTTONS_Y, 75, 23)));
            }
            return parts;
        }
        if let Some(frame) = self.drop_frame() {
            for i in 0..self.show_choices().len() {
                parts.push((Part::ShowRow(i), Rect::new(frame.x + 1, frame.y + 1 + i as i32 * DROP_ROW, frame.w - 2, DROP_ROW)));
            }
        }
        let (help, close) = dialog::title_button_rects(SIZE.0);
        parts.extend([(Part::TitleHelp, help), (Part::TitleClose, close)]);
        for (i, t) in self.tabs(font).into_iter().enumerate() {
            let r = if i == self.page { Rect::new(t.x - 2, t.y - 2, t.w + 4, t.h + 2) } else { t };
            parts.push((Part::Tab(i), r));
        }
        if let (Page::ScreenSaver, Some(page)) = (self.current_page(), self.saver.as_ref()) {
            parts.extend(saver::parts(page));
            for (part, x) in BUTTONS {
                parts.push((part, Rect::new(x, BUTTONS_Y, 75, 23)));
            }
            return parts;
        }
        if let (Page::Effects, Some(e)) = (self.current_page(), self.effects.as_ref()) {
            let l = effects::layout(self.era);
            if let Some([left, right, thumb, page_left, page_right]) = e.bar_parts(l.list) {
                parts.extend([
                    (Part::IconScroll(Bar::Up), left),
                    (Part::IconScroll(Bar::Down), right),
                    (Part::IconScroll(Bar::Thumb), thumb),
                    (Part::IconScroll(Bar::PageUp), page_left),
                    (Part::IconScroll(Bar::PageDown), page_right),
                ]);
            }
            let focused = self.focus == Part::IconList;
            parts.extend(e.icon_rects(font, l.list, focused).into_iter().map(|(i, r)| (Part::Icon(i), r)));
            parts.push((Part::IconList, l.list));
            parts.push((Part::ToggleIcon, l.toggle));
            parts.push((Part::ShowAll, l.show_all));
            for (part, x) in BUTTONS {
                parts.push((part, Rect::new(x, BUTTONS_Y, 75, 23)));
            }
            return parts;
        }
        for which in [Which::Wallpaper, Which::Pattern] {
            if let Some(list) = self.list(which) {
                parts.extend(list.scroll_parts(which));
                parts.extend(list.shown_rows().into_iter().map(|(i, r)| (Part::Row(which, i), r)));
                parts.push((Part::List(which), list.rect));
            }
        }
        match self.era {
            Era::Win95 => {
                parts.push((Part::EditPattern, du(o, 55, 175, 61, 14)));
                parts.push((Part::Browse, du(o, 177, 175, 61, 14)));
                for (part, r, label) in [(Part::Tile, du(o, 170, 196, 27, 8), "&Tile"), (Part::Center, du(o, 205, 196, 34, 8), "&Center")] {
                    parts.push((part, Rect::new(r.x, r.y, r.w.max(16 + font.measure_label(label) + 1), r.h)));
                }
            }
            Era::Win98 => {
                parts.push((Part::Browse, du(o, 187, 144, 50, 14)));
                parts.push((Part::PatternButton, du(o, 187, 162, 50, 14)));
                parts.push((Part::ShowList, self.show_field()));
            }
            Era::Win2000 => {
                parts.push((Part::Browse, du(o, 195, 142, 50, 14)));
                parts.push((Part::ShowList, self.show_field()));
                parts.push((Part::PatternButton, du(o, 195, 195, 50, 14)));
            }
        }
        for (part, x) in BUTTONS {
            parts.push((part, Rect::new(x, BUTTONS_Y, 75, 23)));
        }
        parts
    }

    /// Paints the whole window (404x448).
    pub fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        if self.xp {
            self.paint_xp(fb, theme, fonts);
            return;
        }
        let c = &theme.colors;
        let font = dialog_font(self.era, fonts);
        let keys = self.show_keys;
        let parts = self.parts(fonts);
        let rect = |part: Part| parts.iter().find(|(p, _)| *p == part).map(|&(_, r)| r);
        let held = |part: Part| self.pressed == Some(part);
        let buttons = TitleButtons {
            help: rect(Part::TitleHelp).map(|r| (r, held(Part::TitleHelp))),
            close: rect(Part::TitleClose).map(|r| (r, held(Part::TitleClose))),
        };
        dialog::window_frame(fb, theme, fonts, self.era, self.title(), &buttons);

        // The tabs not chosen, the page's frame, then the chosen tab over the frame's top line.
        let tabs = self.tabs(font);
        for (i, &t) in tabs.iter().enumerate() {
            if i != self.page {
                tab(fb, c, t);
                font.draw(fb, t.x + TAB_PAD, t.y + 3, self.pages[i].title(), c.text);
            }
        }
        crate::properties::page_frame(fb, c, PAGE);
        if let Some(&t) = tabs.get(self.page) {
            let drawn = Rect::new(t.x - 2, t.y - 2, t.w + 4, t.h + 3);
            crate::properties::front_tab(fb, c, drawn);
            // Under the chosen tab the page's light inner line is not drawn (the Reference PCs).
            if !c.luna {
                fb.fill(Rect::new(drawn.x + 2, PAGE.y + 1, drawn.w - 2, 1), c.face);
            }
            font.draw(fb, t.x + TAB_PAD, drawn.y + 3, self.pages[self.page].title(), c.text);
            if self.focus == Part::Tab(self.page) && keys {
                dialog::focus_dots(fb, t.inset(1, 1, 1, 1), (0, 0), c.text);
            }
        }

        let framed = self.default_button();
        let button = |fb: &mut Framebuffer, part: Part, label: &str| {
            if let Some(r) = rect(part) {
                let focused = self.focus == part && keys;
                dialog::push_button(fb, theme, font, r, label, framed == part, held(part), focused, self.enabled(part), keys);
            }
        };
        if let (Page::Effects, Some(e)) = (self.current_page(), self.effects.as_ref()) {
            let l = effects::layout(self.era);
            effects::paint_static(fb, theme, font, &l, keys);
            let focused = self.focus == Part::IconList;
            e.paint_list(fb, theme, font, l.list, focused, held(Part::IconScroll(Bar::Up)), held(Part::IconScroll(Bar::Down)));
            button(fb, Part::ToggleIcon, e.toggle_label());
            button(fb, Part::ShowAll, effects::SHOW_ALL);
            for (part, label) in [(Part::Ok, "OK"), (Part::Cancel, "Cancel"), (Part::Apply, "&Apply")] {
                button(fb, part, label);
            }
            return;
        }
        if self.current_page() == Page::Settings {
            settings::paint(fb, theme, font, self.era, self.screen_size, keys);
            let focused = self.focus == Part::ColorList && self.color_drop.is_none();
            let text = settings::mode_name(self.era, self.colors);
            settings::paint_field(fb, theme, font, settings::layout(self.era).field, text, focused, held(Part::ColorList), keys);
            for (part, label) in [(Part::Ok, "OK"), (Part::Cancel, "Cancel"), (Part::Apply, "&Apply")] {
                button(fb, part, label);
            }
            if let Some(hover) = self.color_drop {
                settings::paint_drop(fb, theme, font, self.era, hover);
            }
            return;
        }

        if let (Page::ScreenSaver, Some(page)) = (self.current_page(), self.saver.as_ref()) {
            let (mx, my) = self.monitor_at();
            // The monitor with a black screen: the host's preview child window covers
            // it while a saver is chosen; black is what "(None)" shows.
            display::paint_monitor_layer(fb, theme, mx, my, &Choice::plain(), None);
            fb.fill(self.saver_preview_rect(), rgb(0x000000));
            saver::paint_controls(fb, theme, font, page, self.focus, self.pressed, keys);
            for (part, label) in [(Part::Ok, "OK"), (Part::Cancel, "Cancel"), (Part::Apply, "&Apply")] {
                button(fb, part, label);
            }
            return;
        }

        let (mx, my) = self.monitor_at();
        self.paint_monitor(fb, theme, mx, my);

        let o = ORIGIN;
        let text = |fb: &mut Framebuffer, r: Rect, label: &str, enabled: bool| {
            if enabled {
                font.draw_label(fb, (r.x, r.y), label, i32::MAX, c.text, keys);
            } else {
                // Etched, cut at the control's own height (2000's grayed Picture Display:).
                font.draw_label(fb, (r.x + 1, r.y + 1), label, i32::MAX, c.etch, keys);
                fb.fill(Rect::new(r.x, r.bottom(), font.measure_label(label) + 2, 1), c.face);
                font.draw_label(fb, (r.x, r.y), label, i32::MAX, c.shadow, keys);
            }
        };
        // A group box's control rectangle starts at its label's top; the frame runs through the
        // label's middle.
        let group = |fb: &mut Framebuffer, r: Rect, label: &str| {
            let frame = Rect::new(r.x, r.y + 6, r.w, r.h - 6);
            group_box(fb, c, font, frame, label, keys);
        };
        let scroll_held = |which: Which| match self.pressed {
            Some(Part::Scroll(w, b)) if w == which => Some(b),
            _ => None,
        };
        match self.era {
            Era::Win95 => {
                group(fb, du(o, 7, 118, 115, 92), "&Pattern");
                group(fb, du(o, 129, 118, 115, 92), "&Wallpaper");
                if let Some(list) = &self.patterns {
                    let focused = self.focus == Part::List(Which::Pattern);
                    paint_box(fb, theme, font, list, &self.pattern_names, focused && keys, scroll_held(Which::Pattern), true);
                }
                let focused = self.focus == Part::List(Which::Wallpaper);
                paint_box(fb, theme, font, &self.wallpapers, &self.wallpaper_names, focused && keys, scroll_held(Which::Wallpaper), true);
                button(fb, Part::EditPattern, "&Edit Pattern...");
                button(fb, Part::Browse, "&Browse...");
                text(fb, du(o, 135, 196, 26, 8), "&Display:", true);
                for (part, label, on) in [(Part::Tile, "&Tile", self.shown.show == Show::Tile), (Part::Center, "&Center", self.shown.show != Show::Tile)] {
                    let Some(r) = rect(part) else { continue };
                    let rows: &[&str] = if dialog::luna_option(fb, c, r.x + 1, r.y, on, held(part), true) {
                        &[]
                    } else if on {
                        OPTION_ON
                    } else {
                        OPTION_OFF
                    };
                    dialog::art(fb, rows, r.x + 1, r.y, |b| match b {
                        b'g' => Some(c.shadow),
                        b'#' => Some(c.dark_shadow),
                        b'W' => Some(if held(part) { c.face } else { c.highlight }),
                        b'l' => Some(c.light),
                        _ => None,
                    });
                    // The words 18 in (the Reference PC).
                    let (tx, ty) = (r.x + 18, r.y);
                    font.draw_label(fb, (tx, ty), label, i32::MAX, c.text, keys);
                    if self.focus == part && keys {
                        let w = font.measure_label(label);
                        // Drawn over the words as Windows' focus rectangle is: where a dot meets the access
                        // key's line it shows the face (the Reference PC).
                        let f = Rect::new(tx - 1, ty, w + 2, font.height);
                        for y in f.y..f.bottom() {
                            for x in f.x..f.right() {
                                let edge = x == f.x || y == f.y || x == f.right() - 1 || y == f.bottom() - 1;
                                if edge && (x - r.x + y - r.y).rem_euclid(2) == 1 && x >= 0 && y >= 0 && x < fb.width && y < fb.height {
                                    let p = fb.get(x, y);
                                    fb.set(x, y, if p == c.text { c.face } else { c.text });
                                }
                            }
                        }
                    }
                }
            }
            era => {
                if era == Era::Win98 {
                    group(fb, du(o, 7, 118, 238, 93), "Wallpaper");
                    text(fb, du(o, 13, 132, 162, 10), "&Select an HTML Document or a picture:", true);
                    text(fb, du(o, 187, 181, 50, 10), "&Display:", true);
                } else {
                    text(fb, du(o, 7, 131, 238, 8), "&Select a background picture or HTML document as Wallpaper:", true);
                    // 2000 grays its label with the list, 98 does not (the Reference PCs).
                    text(fb, du(o, 195, 164, 50, 8), "Picture &Display:", self.enabled(Part::ShowList));
                }
                self.paint_view(fb, theme, font, scroll_held(Which::Wallpaper));
                button(fb, Part::Browse, "&Browse...");
                button(fb, Part::PatternButton, "&Pattern...");
                self.paint_show_field(fb, theme, font);
            }
        }
        for (part, _) in BUTTONS {
            let label = match part {
                Part::Ok => "OK",
                Part::Cancel => "Cancel",
                _ => "&Apply",
            };
            button(fb, part, label);
        }
        // The open Display list, over everything.
        if let (Some(hover), Some(frame)) = (self.drop, self.drop_frame()) {
            fb.fill(frame, rgb(0xFFFFFF));
            fb.frame(frame, c.text, c.text);
            for (i, show) in self.show_choices().iter().enumerate() {
                let row = Rect::new(frame.x + 1, frame.y + 1 + DROP_ROW * i as i32, frame.w - 2, DROP_ROW);
                let ink = if i == hover {
                    fb.fill(row, c.menu_highlight);
                    c.menu_highlight_text
                } else {
                    c.text
                };
                font.draw(fb, row.x + 2, row.y, show.label(), ink);
                if i == hover {
                    focus_dots(fb, theme, row, (row.x, row.y));
                }
            }
        }
    }

    /// 98's and 2000's list view: each wallpaper's small picture and its name, the selected one's
    /// name in the selection color (the face color while the list does not have the keyboard) and
    /// its picture as drawn selected.
    fn paint_view(&self, fb: &mut Framebuffer, theme: &Theme, font: &Font, held: Option<Bar>) {
        let c = &theme.colors;
        let list = &self.wallpapers;
        dialog::well(fb, list.rect, c);
        let rows = list.rows_rect();
        let mut area = Framebuffer::new(rows.w, rows.h, rgb(0xFFFFFF));
        let focused = self.focus == Part::List(Which::Wallpaper);
        let (none, bitmap, picture) =
            if self.era == Era::Win2000 { (&NONE_2000, &BITMAP_2000, &PICTURE_2000) } else { (&NONE_98, &BITMAP_98, &PICTURE_98) };
        for (i, name) in self.wallpaper_names.iter().enumerate() {
            let r = list.row_rect(i);
            let y = r.y - rows.y;
            if y + r.h <= 0 || y >= rows.h {
                continue;
            }
            let selected = i == list.sel;
            let small = match self.wallpaper_kinds.get(i) {
                Some(Kind::None) => none,
                Some(Kind::Picture) => picture,
                _ => bitmap,
            };
            // The picture shows selected while the list has the keyboard (98), always (2000).
            let as_selected = selected && (focused || self.era == Era::Win2000);
            let picture = small_picture(theme, if as_selected { small.selected } else { small.plain });
            area.draw_icon(&picture, 2, y);
            let w = font.measure(name);
            // The label's box: the text 2 in, 6 more after it (the Reference PCs).
            let label = Rect::new(18, y, w + 8, r.h);
            let ink = if selected && focused {
                area.fill(label, c.menu_highlight);
                c.menu_highlight_text
            } else if selected {
                area.fill(label, c.face);
                c.text
            } else {
                c.text
            };
            font.draw(&mut area, label.x + 2, y + 2, name, ink);
            if selected && focused && self.show_keys {
                focus_dots(&mut area, theme, label, (0, 0));
            }
        }
        fb.blit(&area, rows.x, rows.y);
        if let Some(bar) = list.scroll() {
            bar.paint(fb, c, list.top, held == Some(Bar::Up), held == Some(Bar::Down));
        }
    }

    /// The Display list's field: what is chosen, highlighted while it has the keyboard; grayed
    /// (the face inside, the words etched) while no wallpaper is chosen.
    fn paint_show_field(&self, fb: &mut Framebuffer, theme: &Theme, font: &Font) {
        let c = &theme.colors;
        let r = self.show_field();
        let field = dialog::well(fb, r, c);
        let item = Rect::new(field.x + 1, field.y + 1, field.w - 2 - 16, field.h - 2);
        let text = self.show_text();
        let enabled = self.enabled(Part::ShowList);
        if !enabled {
            // Grayed (the Reference PCs): the face inside, the words plain gray.
            fb.fill(field, c.face);
            font.draw(fb, item.x + 1, item.y + 1, text, c.shadow);
        } else {
            let focused = self.focus == Part::ShowList && self.drop.is_none();
            let ink = if focused {
                fb.fill(item, c.menu_highlight);
                c.menu_highlight_text
            } else {
                c.text
            };
            font.draw(fb, item.x + 1, item.y + 1, text, ink);
            if focused && self.show_keys {
                combo_focus(fb, theme, item);
            }
        }
        let button = Rect::new(field.right() - 16, field.y, 16, field.h);
        dialog::drop_down(fb, button, c, self.pressed == Some(Part::ShowList));
        if !enabled {
            // Its arrow grayed: gray over a white copy one pixel right and down.
            for row in 0..4 {
                fb.hline(button.x + 4 + row, button.y + 6 + row, 7 - 2 * row, c.face);
            }
            for row in 0..4 {
                fb.hline(button.x + 5 + row, button.y + 7 + row, 7 - 2 * row, c.highlight);
            }
            for row in 0..4 {
                fb.hline(button.x + 4 + row, button.y + 6 + row, 7 - 2 * row, c.shadow);
            }
        }
    }
}

/// Display Properties as a window of the control kit.
#[derive(Clone, Debug)]
pub struct DisplayWindow {
    pub props: DisplayProperties,
    parts: Vec<(Part, Rect)>,
    /// Where the Effects page's scroll thumb was grabbed (x).
    grab_x: i32,
}

impl DisplayWindow {
    pub fn new(props: DisplayProperties, fonts: &Fonts) -> DisplayWindow {
        let parts = props.parts(fonts);
        DisplayWindow { props, parts, grab_x: 0 }
    }

    fn open_or_close_drop(&mut self) {
        let p = &mut self.props;
        p.drop = match p.drop {
            Some(_) => None,
            None => Some(p.show_choices().iter().position(|&s| s == p.shown.show).unwrap_or(0)),
        };
    }

    /// Opens the colours' list on the chosen mode, or closes it as it was.
    fn open_or_close_colors(&mut self) {
        let p = &mut self.props;
        p.color_drop = match p.color_drop {
            Some(_) => None,
            None => Some(p.color_at()),
        };
    }

    /// A key in the Settings tab's colours' list, as in Windows' drop-down lists: closed, the
    /// arrows, Home and End choose at once; open, they move the highlight, Enter takes it, Esc
    /// leaves the choice as it was; F4 opens and closes it.
    fn color_key(&mut self, key: Key) -> Option<Vec<Effect<Part>>> {
        let p = &mut self.props;
        let n = settings::MODES.len();
        match (key, p.color_drop) {
            (Key::Enter, Some(hover)) => {
                p.color_drop = None;
                p.choose_color(hover);
            }
            (Key::Escape, Some(_)) => p.color_drop = None,
            (Key::F4, _) => self.open_or_close_colors(),
            (Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End, drop) => {
                let at = drop.unwrap_or_else(|| p.color_at());
                let to = match key {
                    Key::Home => 0,
                    Key::End => n - 1,
                    Key::Up | Key::Left => at.saturating_sub(1),
                    _ => (at + 1).min(n - 1),
                };
                if drop.is_some() {
                    p.color_drop = Some(to);
                } else {
                    p.choose_color(to);
                }
            }
            _ => return None,
        }
        Some(Vec::new())
    }

    /// A key on the Screen Saver page: the saver list as Windows' drop-down lists
    /// (closed, the arrows choose at once and the preview follows; open, they move
    /// the highlight, Enter takes it, Esc leaves it; F4 opens and closes), the wait
    /// field's arrows, and Enter on its buttons.
    fn saver_key(&mut self, key: Key) -> Option<Vec<Effect<Part>>> {
        let p = &mut self.props;
        let page = p.saver.as_mut()?;
        match p.focus {
            Part::SaverList => {
                let n = page.entries.len();
                match (key, page.drop) {
                    (Key::Enter, Some(hover)) => {
                        page.drop = None;
                        page.choose_row(hover);
                    }
                    (Key::Escape, Some(_)) => page.drop = None,
                    (Key::F4, _) => {
                        page.drop = match page.drop {
                            Some(_) => None,
                            None => Some(page.sel),
                        }
                    }
                    (Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End | Key::PageUp | Key::PageDown, drop) => {
                        let at = drop.unwrap_or(page.sel);
                        let to = match key {
                            Key::Home => 0,
                            Key::End => n - 1,
                            Key::Up | Key::Left | Key::PageUp => at.saturating_sub(1),
                            _ => (at + 1).min(n - 1),
                        };
                        if drop.is_some() {
                            page.drop = Some(to);
                        } else {
                            page.choose_row(to);
                        }
                    }
                    _ => return None,
                }
                Some(Vec::new())
            }
            Part::SaverWait => match key {
                Key::Up | Key::Right => {
                    page.step_wait(1);
                    Some(Vec::new())
                }
                Key::Down | Key::Left => {
                    page.step_wait(-1);
                    Some(Vec::new())
                }
                Key::Home => {
                    page.set_wait(1);
                    Some(Vec::new())
                }
                Key::End => {
                    page.set_wait(999);
                    Some(Vec::new())
                }
                _ => None,
            },
            Part::SaverRegister if key == Key::Enter => {
                page.toggle_registered();
                Some(Vec::new())
            }
            part @ (Part::SaverSettings | Part::SaverPreview) if key == Key::Enter => Some(self.act(part)),
            _ => None,
        }
    }

    fn focused_list(&self) -> Option<Which> {
        match self.props.focus {
            Part::List(w) => Some(w),
            _ => None,
        }
    }

    /// Carries out a push button: the Effects page's two act on the page itself, the others go to
    /// the host.
    fn act(&mut self, part: Part) -> Vec<Effect<Part>> {
        if !self.props.enabled(part) {
            return Vec::new();
        }
        match part {
            Part::ToggleIcon => {
                self.props.toggle_icon();
                Vec::new()
            }
            Part::ShowAll => {
                self.props.show_all_icons();
                // Grayed now: the keyboard goes to the list (as Windows moves it off a grayed button).
                self.props.focus = Part::IconList;
                Vec::new()
            }
            p => vec![Effect::Activate(p)],
        }
    }
}

impl kit::Form for DisplayWindow {
    type Part = Part;

    fn title(&self) -> &str {
        self.props.title()
    }
    fn size(&self) -> (i32, i32) {
        SIZE
    }
    fn layout(&mut self, fonts: &Fonts) {
        self.parts = self.props.parts(fonts);
    }
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        self.props.paint(fb, theme, fonts);
    }
    fn set_screen(&mut self, x: i32, y: i32) {
        self.props.screen = (x, y);
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        self.parts.iter().find(|(_, r)| r.contains(x, y)).map(|&(p, _)| p)
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        self.parts.iter().find(|(p, _)| *p == part).map(|&(_, r)| r)
    }
    fn enabled(&self, part: Part) -> bool {
        self.props.enabled(part)
    }
    fn focus(&self) -> Part {
        self.props.focus
    }
    fn set_focus(&mut self, part: Part) {
        self.props.focus = part;
        self.props.drop = None;
        self.props.color_drop = None;
        if let Some(page) = self.props.saver.as_mut() {
            page.drop = None;
        }
    }
    fn tab_stops(&self) -> Vec<Part> {
        self.props.tab_stops()
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.props.pressed = part;
    }
    fn show_keys(&mut self) {
        self.props.show_keys = true;
    }
    fn enter(&self) -> Part {
        self.props.default_button()
    }
    fn escape(&self) -> Part {
        Part::Cancel
    }

    fn key(&mut self, key: Key, _mods: Mods) -> Option<Vec<Effect<Part>>> {
        if self.props.current_page() == Page::ScreenSaver {
            return self.saver_key(key);
        }
        if self.props.current_page() == Page::Settings && self.props.focus == Part::ColorList {
            return self.color_key(key);
        }
        if self.props.current_page() == Page::Effects {
            let p = &mut self.props;
            match (p.focus, key) {
                // The list's keys: Left and Right to the icon beside, Home and End to the first and
                // last (one row: Up and Down find nothing above or below).
                (Part::IconList, Key::Left | Key::Right | Key::Home | Key::End | Key::Up | Key::Down) => {
                    if let Some(e) = p.effects.as_ref() {
                        let (sel, last) = (e.sel, e.icons.len().saturating_sub(1));
                        let to = match key {
                            Key::Left => sel.saturating_sub(1),
                            Key::Right => (sel + 1).min(last),
                            Key::Home => 0,
                            Key::End => last,
                            _ => sel,
                        };
                        p.select_icon(to);
                    }
                    return Some(Vec::new());
                }
                (part @ (Part::ToggleIcon | Part::ShowAll), Key::Enter) => return Some(self.act(part)),
                _ => {}
            }
        }
        if self.props.focus == Part::ShowList && self.props.enabled(Part::ShowList) {
            let p = &mut self.props;
            let n = p.show_choices().len();
            match (key, p.drop) {
                (Key::Enter, Some(hover)) => {
                    p.drop = None;
                    p.choose(Part::ShowRow(hover));
                    return Some(Vec::new());
                }
                (Key::Escape, Some(_)) => {
                    p.drop = None;
                    return Some(Vec::new());
                }
                (Key::F4, _) => {
                    self.open_or_close_drop();
                    return Some(Vec::new());
                }
                (Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End, drop) => {
                    let at = drop.unwrap_or_else(|| p.show_choices().iter().position(|&s| s == p.shown.show).unwrap_or(0));
                    let to = match key {
                        Key::Home => 0,
                        Key::End => n - 1,
                        Key::Up | Key::Left => at.saturating_sub(1),
                        _ => (at + 1).min(n - 1),
                    };
                    if drop.is_some() {
                        p.drop = Some(to);
                    } else {
                        p.choose(Part::ShowRow(to));
                    }
                    return Some(Vec::new());
                }
                _ => {}
            }
        }
        if let Some(which) = self.focused_list() {
            let page = self.props.list(which).map_or(1, |l| l.page() as i32);
            let delta = match key {
                Key::Up | Key::Left => -1,
                Key::Down | Key::Right => 1,
                Key::PageUp => -(page - 1).max(1),
                Key::PageDown => (page - 1).max(1),
                Key::Home => -10_000,
                Key::End => 10_000,
                _ => return None,
            };
            self.props.step(which, delta);
            return Some(Vec::new());
        }
        let p = &mut self.props;
        match key {
            Key::Up | Key::Down | Key::Left | Key::Right if matches!(p.focus, Part::Tile | Part::Center) => {
                let next = if p.focus == Part::Tile { Part::Center } else { Part::Tile };
                p.focus = next;
                p.choose(next);
                Some(Vec::new())
            }
            Key::Left | Key::Right if matches!(p.focus, Part::Tab(_)) => Some(Vec::new()),
            _ => None,
        }
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if !ch.is_alphanumeric() {
            return Vec::new();
        }
        self.props.show_keys = true;
        // On the Screen Saver page: a digit in the wait field, a letter in the saver
        // list (to the next saver that starts with it).
        if self.props.current_page() == Page::ScreenSaver {
            match self.props.focus {
                Part::SaverWait if ch.is_ascii_digit() => {
                    if let Some(page) = self.props.saver.as_mut() {
                        page.type_wait_digit(ch as u32 - '0' as u32);
                    }
                    return Vec::new();
                }
                Part::SaverList => {
                    if let Some(page) = self.props.saver.as_mut()
                        && let Some(i) = page.find(ch)
                    {
                        match page.drop.as_mut() {
                            Some(hover) => *hover = i,
                            None => {
                                page.choose_row(i);
                            }
                        }
                    }
                    return Vec::new();
                }
                _ => {}
            }
        }
        // In the colours' list a letter or digit goes to the next entry that starts with it.
        if self.props.current_page() == Page::Settings && self.props.focus == Part::ColorList {
            let names = self.props.color_choices();
            let from = self.props.color_drop.unwrap_or_else(|| self.props.color_at());
            let n = names.len();
            let found = (1..=n).map(|k| (from + k) % n).find(|&i| names[i].chars().next().is_some_and(|c| c.eq_ignore_ascii_case(&ch)));
            if let Some(i) = found {
                match self.props.color_drop.as_mut() {
                    Some(h) => *h = i,
                    None => {
                        self.props.choose_color(i);
                    }
                }
                return Vec::new();
            }
        }
        // In the Effects page's list a letter goes to the next icon whose name starts with it.
        if self.props.focus == Part::IconList {
            if let Some(e) = self.props.effects.as_ref() {
                let n = e.icons.len();
                let found = (1..=n)
                    .map(|k| (e.sel + k) % n)
                    .find(|&i| e.icons[i].name_in(e.era).chars().next().is_some_and(|c| c.eq_ignore_ascii_case(&ch)));
                if let Some(i) = found {
                    self.props.select_icon(i);
                }
            }
            return Vec::new();
        }
        // In a list a letter goes to the next entry that starts with it.
        if let Some(which) = self.focused_list() {
            let names = self.props.names(which).to_vec();
            if let Some(i) = self.props.list(which).and_then(|l| l.find(&names, ch)) {
                self.props.choose(Part::Row(which, i));
            }
            return Vec::new();
        }
        if self.props.focus == Part::ShowList && self.props.enabled(Part::ShowList) {
            let choices = self.props.show_choices();
            if let Some(i) = choices.iter().position(|s| s.label().starts_with(ch.to_ascii_uppercase())) {
                match self.props.drop.as_mut() {
                    Some(h) => *h = i,
                    None => {
                        self.props.choose(Part::ShowRow(i));
                    }
                }
            }
            return Vec::new();
        }
        self.access(ch)
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        let p = &mut self.props;
        p.drop = None;
        p.color_drop = None;
        if let Some(page) = p.saver.as_mut() {
            page.drop = None;
        }
        match p.access_key(ch) {
            Some(Part::SaverRegister) => {
                p.focus = Part::SaverRegister;
                if let Some(page) = p.saver.as_mut() {
                    page.toggle_registered();
                }
            }
            Some(part @ (Part::SaverList | Part::SaverWait)) => p.focus = part,
            Some(part @ (Part::Tile | Part::Center)) => {
                p.focus = part;
                p.choose(part);
            }
            Some(part @ (Part::List(_) | Part::ShowList | Part::IconList | Part::ColorList)) => p.focus = part,
            Some(part @ (Part::ToggleIcon | Part::ShowAll)) => {
                p.focus = part;
                return self.act(part);
            }
            Some(part) => {
                p.focus = part;
                return kit::activate(self, part);
            }
            None => {}
        }
        Vec::new()
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        let f = self.props.focus;
        match f {
            Part::SaverRegister => {
                if let Some(page) = self.props.saver.as_mut() {
                    page.toggle_registered();
                }
            }
            Part::Tile | Part::Center => {
                self.props.choose(f);
            }
            Part::ToggleIcon | Part::ShowAll => return self.act(f),
            f if f.is_push_button() => return kit::activate(self, f),
            _ => {}
        }
        Vec::new()
    }

    fn press(&mut self, part: Option<Part>, x: i32, _y: i32) -> Press<Part> {
        // While the Display list is open a press takes its entry, or closes it.
        if self.props.drop.take().is_some() {
            if let Some(Part::ShowRow(i)) = part {
                self.props.choose(Part::ShowRow(i));
            }
            return Press::Done;
        }
        // So does the saver list.
        if let Some(page) = self.props.saver.as_mut()
            && page.drop.take().is_some()
        {
            if let Some(Part::SaverRow(i)) = part {
                page.choose_row(i);
            }
            return Press::Done;
        }
        // So does the colours' list.
        if self.props.color_drop.take().is_some() {
            if let Some(Part::ColorRow(i)) = part {
                self.props.choose_color(i);
            }
            return Press::Done;
        }
        match part {
            Some(Part::SaverList) => {
                self.props.focus = Part::SaverList;
                if let Some(page) = self.props.saver.as_mut() {
                    page.drop = Some(page.sel);
                }
            }
            Some(Part::SaverWait) if self.props.enabled(Part::SaverWait) => {
                self.props.focus = Part::SaverWait;
            }
            Some(part @ (Part::SaverWaitUp | Part::SaverWaitDown)) if self.props.enabled(part) => {
                self.props.focus = Part::SaverWait;
                if let Some(page) = self.props.saver.as_mut() {
                    page.step_wait(if part == Part::SaverWaitUp { 1 } else { -1 });
                }
            }
            Some(Part::SaverRegister) if self.props.enabled(Part::SaverRegister) => {
                self.props.focus = Part::SaverRegister;
                if let Some(page) = self.props.saver.as_mut() {
                    page.toggle_registered();
                }
            }
            Some(Part::ColorList) => {
                self.props.focus = Part::ColorList;
                self.open_or_close_colors();
            }
            Some(Part::ShowList) if self.props.enabled(Part::ShowList) => {
                self.props.focus = Part::ShowList;
                self.open_or_close_drop();
            }
            Some(Part::Tab(i)) => {
                self.props.show_page(i);
                // The Effects page came up with the keyboard in its list (the Reference PCs'
                // captures: its selected icon drawn selected); a page without icons keeps it on the tab.
                self.props.focus = if self.props.current_page() == Page::Effects && self.props.enabled(Part::IconList) {
                    Part::IconList
                } else if self.props.current_page() == Page::ScreenSaver {
                    // The page comes up with the keyboard in its saver list.
                    Part::SaverList
                } else if self.props.current_page() == Page::Settings {
                    // The Reference PCs' captures: the list highlighted as the page came up.
                    Part::ColorList
                } else {
                    Part::Tab(i)
                };
            }
            Some(Part::Icon(i)) => {
                self.props.focus = Part::IconList;
                self.props.select_icon(i);
            }
            Some(Part::IconList) => {
                if self.props.enabled(Part::IconList) {
                    self.props.focus = Part::IconList;
                }
            }
            Some(part @ Part::IconScroll(bar)) => {
                let list = self.props.icon_list();
                let width = self.props.effects.as_ref().map_or(0, |e| e.area(list).w);
                match bar {
                    Bar::Up | Bar::Down => {
                        self.props.scroll_icons(if bar == Bar::Up { -effects::LINE } else { effects::LINE });
                        return Press::Hold(part);
                    }
                    Bar::PageUp => self.props.scroll_icons(-width),
                    Bar::PageDown => self.props.scroll_icons(width),
                    Bar::Thumb => {
                        // The thumb follows the pointer across (`drag` reads x from where it was
                        // grabbed).
                        self.grab_x = x;
                        return Press::Grab(part, self.props.effects.as_ref().map_or(0, |e| e.left));
                    }
                }
            }
            Some(Part::Row(which, i)) => {
                self.props.focus = Part::List(which);
                self.props.choose(Part::Row(which, i));
            }
            Some(Part::List(which)) => self.props.focus = Part::List(which),
            Some(part @ Part::Scroll(which, bar)) => {
                let p = &mut self.props;
                let page = p.list(which).map_or(1, |l| l.page() as i32);
                match bar {
                    Bar::Up | Bar::Down => {
                        p.scroll(which, if bar == Bar::Up { -1 } else { 1 });
                        return Press::Hold(part);
                    }
                    Bar::PageUp => p.scroll(which, -page),
                    Bar::PageDown => p.scroll(which, page),
                    Bar::Thumb => return Press::Grab(part, p.list(which).map_or(0, |l| l.top as i32)),
                }
            }
            Some(part) if self.props.enabled(part) => {
                if !matches!(part, Part::TitleHelp | Part::TitleClose) {
                    self.props.focus = part;
                }
                return Press::Hold(part);
            }
            Some(_) => {}
            None => return Press::Nothing,
        }
        Press::Done
    }

    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        match part {
            Part::Tile | Part::Center => {
                self.props.choose(part);
                Vec::new()
            }
            Part::ToggleIcon | Part::ShowAll => self.act(part),
            p if p.is_push_button() || matches!(p, Part::TitleHelp | Part::TitleClose) => vec![Effect::Activate(p)],
            _ => Vec::new(),
        }
    }

    /// A double click on an icon of the Effects page's list: it is taken off or put back on the
    /// page, as the first button does (ours: the original's double click did nothing).
    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        if self.props.current_page() != Page::Effects {
            return None;
        }
        let Some(Part::Icon(i)) = kit::Form::hit(self, x, y) else { return None };
        self.props.focus = Part::IconList;
        self.props.select_icon(i);
        self.props.toggle_icon();
        Some(Vec::new())
    }

    fn drag(&mut self, part: Part, grab_y: i32, grab_top: i32, x: i32, y: i32) -> bool {
        if part == Part::IconScroll(Bar::Thumb) {
            let list = self.props.icon_list();
            let Some(e) = self.props.effects.as_mut() else { return false };
            let left = e.dragged(list, grab_top, x - self.grab_x);
            let changed = left != e.left;
            e.set_left(list, left);
            return changed;
        }
        let Part::Scroll(which, Bar::Thumb) = part else { return false };
        let Some(list) = self.props.list_mut(which) else { return false };
        let Some(bar) = list.scroll() else { return false };
        let top = bar.dragged(grab_top, y - grab_y);
        let changed = top != list.top;
        list.set_top(top);
        changed
    }

    fn alt_key(&mut self, key: Key) -> bool {
        if self.props.focus == Part::SaverList && matches!(key, Key::Up | Key::Down) {
            if let Some(page) = self.props.saver.as_mut() {
                match page.drop.take() {
                    Some(hover) => {
                        page.choose_row(hover);
                    }
                    None => page.drop = Some(page.sel),
                }
            }
            return true;
        }
        if self.props.focus == Part::ColorList && matches!(key, Key::Up | Key::Down) && self.props.current_page() == Page::Settings {
            match self.props.color_drop.take() {
                Some(hover) => {
                    self.props.choose_color(hover);
                }
                None => self.open_or_close_colors(),
            }
            return true;
        }
        if self.props.focus != Part::ShowList || !matches!(key, Key::Up | Key::Down) || !self.props.enabled(Part::ShowList) {
            return false;
        }
        match self.props.drop.take() {
            Some(hover) => {
                self.props.choose(Part::ShowRow(hover));
            }
            None => self.open_or_close_drop(),
        }
        true
    }

    fn hover(&mut self, x: i32, y: i32) -> bool {
        if let Some(hover) = self.props.saver.as_ref().and_then(|page| page.drop) {
            return match kit::Form::hit(self, x, y) {
                Some(Part::SaverRow(i)) if i != hover => {
                    if let Some(page) = self.props.saver.as_mut() {
                        page.drop = Some(i);
                    }
                    true
                }
                _ => false,
            };
        }
        if let Some(hover) = self.props.color_drop {
            return match kit::Form::hit(self, x, y) {
                Some(Part::ColorRow(i)) if i != hover => {
                    self.props.color_drop = Some(i);
                    true
                }
                _ => false,
            };
        }
        let Some(hover) = self.props.drop else { return false };
        match kit::Form::hit(self, x, y) {
            Some(Part::ShowRow(i)) if i != hover => {
                self.props.drop = Some(i);
                true
            }
            _ => false,
        }
    }

    fn set_active(&mut self, active: bool) {
        if !active {
            self.props.drop = None;
            self.props.color_drop = None;
            if let Some(page) = self.props.saver.as_mut() {
                page.drop = None;
            }
        }
    }

    fn wheel(&mut self, notches: i32) {
        if self.props.current_page() == Page::ScreenSaver {
            if let Some(page) = self.props.saver.as_mut() {
                match self.props.focus {
                    Part::SaverWait => {
                        page.step_wait(notches);
                    }
                    _ => {
                        page.step(-notches);
                    }
                }
            }
            return;
        }
        if self.props.current_page() == Page::Settings {
            return;
        }
        if self.props.current_page() == Page::Effects {
            self.props.scroll_icons(-3 * effects::LINE * notches);
            return;
        }
        let which = self.focused_list().unwrap_or(Which::Wallpaper);
        self.props.scroll(which, -3 * notches);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::{Controller, Form};
    use crate::text::Font;

    fn fonts() -> (Font, Font) {
        let f = Font::parse(include_str!("../../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        (f.clone(), f)
    }

    fn window(era: Era, applied: Choice) -> DisplayWindow {
        let (r, b) = fonts();
        DisplayWindow::new(DisplayProperties::new(era, applied), &Fonts { regular: &r, bold: &b })
    }

    fn relayout(w: &mut DisplayWindow) {
        let (r, b) = fonts();
        w.layout(&Fonts { regular: &r, bold: &b });
    }

    fn centre(w: &DisplayWindow, part: Part) -> (i32, i32) {
        let r = w.rect(part).unwrap_or_else(|| panic!("{part:?} has a place"));
        (r.x + r.w / 2, r.y + r.h / 2)
    }

    fn xp_window(applied: Choice) -> DisplayWindow {
        let (r, b) = fonts();
        DisplayWindow::new(DisplayProperties::new_xp(applied), &Fonts { regular: &r, bold: &b })
    }

    /// The Settings tab (2026-12-12): the last tab, after Effects; its list offers exactly
    /// Bevel95's three colour modes in the look's words; a choice changes nothing before OK or Apply
    /// (`apply_colors` gives the mode to put into effect once); Cancel (no apply) leaves the mode in
    /// effect; the keys of a drop-down list; the grayed controls take no clicks; XP's window has no
    /// such tab.
    #[test]
    fn the_settings_tab_chooses_the_colour_mode() {
        use crate::desktop_icons::own_icon_list;
        for era in Era::ALL {
            let mut w = window(era, Choice::plain());
            w.props.set_colors(Depth::TrueColor);
            if era != Era::Win95 {
                w.props.set_icons(own_icon_list(era, false).into_iter().map(|s| (s, true)).collect());
            }
            let expect: &[Page] = if era == Era::Win95 { &[Page::Background, Page::Settings] } else { &[Page::Background, Page::Effects, Page::Settings] };
            assert_eq!(w.props.pages, expect, "{era:?}");
            assert_eq!(w.props.color_choices().len(), 3);
            assert_eq!(w.props.color_choices()[2], "True Color (32 bit)");
            // A click on the tab: the page, the list with the keyboard.
            relayout(&mut w);
            let last = w.props.pages.len() - 1;
            let (x, y) = centre(&w, Part::Tab(last));
            let mut c = Controller::default();
            c.mouse_down(&mut w, x, y);
            c.mouse_up(&mut w, x, y);
            assert_eq!((w.props.current_page(), w.props.focus), (Page::Settings, Part::ColorList), "{era:?}");
            assert!(!w.props.enabled(Part::Apply));
            // Up: 256 at once on the page, nothing in effect yet; Apply usable.
            w.key(Key::Up, Mods::default());
            assert_eq!((w.props.colors, w.props.colors_applied), (Depth::TwoFiftySix, Depth::TrueColor));
            assert!(w.props.enabled(Part::Apply) && w.props.changed());
            // F4, Up, Enter: 16.
            w.key(Key::F4, Mods::default());
            assert_eq!(w.props.color_drop, Some(1));
            w.key(Key::Up, Mods::default());
            assert_eq!(w.props.colors, Depth::TwoFiftySix, "nothing taken while open");
            w.key(Key::Enter, Mods::default());
            assert_eq!((w.props.color_drop, w.props.colors), (None, Depth::Sixteen));
            // Esc on the open list leaves it as it was.
            w.key(Key::F4, Mods::default());
            w.key(Key::End, Mods::default());
            w.key(Key::Escape, Mods::default());
            assert_eq!(w.props.colors, Depth::Sixteen);
            // A click opens it, a click on an entry takes it; a letter or digit goes to its entry.
            relayout(&mut w);
            let (x, y) = centre(&w, Part::ColorList);
            c.mouse_down(&mut w, x, y);
            c.mouse_up(&mut w, x, y);
            relayout(&mut w);
            let (x, y) = centre(&w, Part::ColorRow(2));
            c.mouse_down(&mut w, x, y);
            c.mouse_up(&mut w, x, y);
            assert_eq!(w.props.colors, Depth::TrueColor);
            w.typed('1');
            assert_eq!(w.props.colors, Depth::Sixteen);
            w.typed('2');
            assert_eq!(w.props.colors, Depth::TwoFiftySix);
            // Apply (or OK): the mode to put into effect, once.
            assert_eq!(w.props.apply_colors(), Some(Depth::TwoFiftySix));
            assert_eq!(w.props.apply_colors(), None);
            assert!(!w.props.changed());
            // Grayed controls take no click: only the list, the tabs, the title buttons and OK, Cancel, Apply.
            relayout(&mut w);
            let l = settings::layout(era);
            for (r, _) in &l.buttons {
                assert_eq!(w.hit(r.x + 3, r.y + 3), None, "{era:?}");
            }
            assert_eq!(w.hit(l.slider.x + 15, l.slider.y + 10), None);
        }
        // Cancel: the window applies nothing (the host closes it without `apply_colors`).
        let mut p = DisplayProperties::new(Era::Win2000, Choice::plain());
        p.set_colors(Depth::Sixteen);
        p.choose_color(2);
        assert_eq!((p.colors, p.colors_applied), (Depth::TrueColor, Depth::Sixteen));
        // XP's window: no Settings tab.
        let mut x = DisplayProperties::new_xp(Choice::plain());
        x.set_colors(Depth::TrueColor);
        assert_eq!(x.pages, [Page::Desktop]);
    }

    /// XP's Display Properties: the Desktop tab alone, its list (None), Bliss and the person's own
    /// picture, Position grayed with (None), Color grayed, and Apply putting the choice in effect.
    #[test]
    fn xps_display_properties_has_its_desktop_tab_and_list() {
        let mut w = xp_window(display::xp_default());
        assert_eq!(w.props.pages, [Page::Desktop]);
        assert_eq!(w.props.wallpaper_names, ["(None)", "Bliss"]);
        assert_eq!(w.props.selected(Which::Wallpaper), Some(1), "Bliss chosen");
        assert!(!w.props.enabled(Part::Apply) && !w.props.enabled(Part::ColorButton));
        assert!(w.props.enabled(Part::ShowList) && w.props.enabled(Part::Browse));
        assert_eq!(w.props.access_key('k'), Some(Part::List(Which::Wallpaper)));
        assert_eq!(w.props.access_key('p'), Some(Part::ShowList));
        assert_eq!(w.props.access_key('c'), None, "Color is grayed");
        // (None): Position grays, Apply lights; Apply puts it in effect.
        assert!(w.props.choose(Part::Row(Which::Wallpaper, 0)));
        assert_eq!(w.props.shown.wallpaper, None);
        assert!(!w.props.enabled(Part::ShowList) && w.props.enabled(Part::Apply));
        let applied = w.props.apply();
        assert_eq!(applied.wallpaper, None);
        assert!(!w.props.enabled(Part::Apply));
        // Bliss tiled.
        w.props.choose(Part::Row(Which::Wallpaper, 1));
        assert!(w.props.choose(Part::ShowRow(1)));
        assert_eq!((w.props.shown.wallpaper.as_deref(), w.props.shown.show), (Some("Bliss"), Show::Tile));
        // The person's own picture comes in at the end, chosen.
        w.props.add_own("C:\\Pictures\\Holiday.jpg");
        assert_eq!(w.props.wallpaper_names, ["(None)", "Bliss", "Holiday"]);
        assert_eq!(w.props.selected(Which::Wallpaper), Some(2));
        relayout(&mut w);
        for part in [Part::Tab(0), Part::List(Which::Wallpaper), Part::Browse, Part::ShowList, Part::ColorButton, Part::CustomizeDesktop, Part::Ok] {
            assert!(w.rect(part).is_some(), "{part:?}");
        }
        // A picture the XP list does not know is (None).
        let w = xp_window(Choice { wallpaper: Some("Forest".into()), ..display::xp_default() });
        assert_eq!(w.props.selected(Which::Wallpaper), Some(0));
    }

    #[test]
    fn each_look_lists_none_first_then_its_own_names() {
        let w = window(Era::Win98, Choice::plain());
        assert_eq!(w.props.wallpaper_names.len(), 21);
        assert_eq!((w.props.wallpaper_names[0].as_str(), w.props.wallpaper_names[1].as_str()), ("(None)", "1stboot"));
        assert!(w.props.patterns.is_none(), "98's patterns are in the Pattern window");
        let w = window(Era::Win95, Choice::plain());
        assert_eq!(w.props.pattern_names.len(), 20);
        assert_eq!(w.props.patterns.unwrap().rows, 20);
        assert_eq!(w.props.wallpaper_names[8], "Setup");
        let w = window(Era::Win2000, Choice::plain());
        assert_eq!(w.props.wallpaper_names.last().unwrap(), "Zapotec");
        assert_eq!(w.props.pattern_names.len(), 14);
    }

    #[test]
    fn it_opens_on_what_is_in_effect_with_apply_grayed() {
        let applied = Choice { wallpaper: Some("Forest".into()), show: Show::Tile, pattern: Some("Daisies".into()) };
        let w = window(Era::Win98, applied.clone());
        assert_eq!(w.props.shown, applied);
        assert_eq!(w.props.selected(Which::Wallpaper), Some(8));
        assert!(!w.props.enabled(Part::Apply));
        assert_eq!(w.props.focus, Part::List(Which::Wallpaper));
        // A name the look does not have opens as "(None)".
        let w = window(Era::Win98, Choice { wallpaper: Some("Zapotec".into()), ..Choice::plain() });
        assert_eq!((w.props.selected(Which::Wallpaper), w.props.shown.wallpaper.clone()), (Some(0), None));
        assert!(!w.props.enabled(Part::Apply));
        // 95 opens with the keyboard in its Pattern list.
        assert_eq!(window(Era::Win95, Choice::plain()).props.focus, Part::List(Which::Pattern));
    }

    #[test]
    fn a_choice_turns_apply_on_and_apply_puts_it_in_effect() {
        let mut w = window(Era::Win98, Choice::plain());
        let mut c = Controller::default();
        c.key(&mut w, Key::Down, Mods::default());
        assert_eq!(w.props.shown.wallpaper.as_deref(), Some("1stboot"));
        assert!(w.props.enabled(Part::Apply));
        // The monitor shows it at once; Apply puts it in effect and grays again.
        let applied = w.props.apply();
        assert_eq!(applied.wallpaper.as_deref(), Some("1stboot"));
        assert!(!w.props.enabled(Part::Apply));
        // Another change after Apply: Cancel (the host closing without OK) leaves what Apply did.
        c.key(&mut w, Key::Down, Mods::default());
        assert_eq!(w.props.applied.wallpaper.as_deref(), Some("1stboot"));
        assert_eq!(w.props.shown.wallpaper.as_deref(), Some("Black Thatch"));
        // Back to what is in effect: nothing to apply.
        c.key(&mut w, Key::Up, Mods::default());
        assert!(!w.props.enabled(Part::Apply));
    }

    #[test]
    fn the_grayed_controls_do_not_act() {
        let mut w = window(Era::Win98, Choice::plain());
        let mut c = Controller::default();
        // Browse... works now: Alt+B reaches the host, and Tab stops on it.
        assert!(c.access(&mut w, 'b') == vec![Effect::Activate(Part::Browse)]);
        assert!(w.tab_stops().contains(&Part::Browse));
        // The Display list is grayed while no wallpaper is chosen.
        assert!(!w.props.enabled(Part::ShowList));
        assert!(!w.props.choose(Part::ShowRow(1)));
        assert_eq!(w.props.shown.show, Show::Center);
        // Tiled, Pattern... grays (patterns show only with Center or no wallpaper).
        w.props.choose(Part::Row(Which::Wallpaper, 3));
        assert!(w.props.enabled(Part::PatternButton));
        w.props.choose(Part::ShowRow(1));
        assert_eq!(w.props.shown.show, Show::Tile);
        assert!(!w.props.enabled(Part::PatternButton));
        assert!(c.access(&mut w, 'p').is_empty());
        // 95: Edit Pattern... is grayed for now.
        let mut w = window(Era::Win95, Choice::plain());
        relayout(&mut w);
        let (x, y) = centre(&w, Part::EditPattern);
        assert!(c.mouse_down(&mut w, x, y).is_empty());
        assert!(c.access(&mut w, 'e').is_empty());
    }

    #[test]
    fn ok_apply_cancel_and_pattern_reach_the_host() {
        let mut w = window(Era::Win2000, Choice::plain());
        let mut c = Controller::default();
        assert!(c.key(&mut w, Key::Enter, Mods::default()) == vec![Effect::Activate(Part::Ok)]);
        assert!(c.key(&mut w, Key::Escape, Mods::default()) == vec![Effect::Activate(Part::Cancel)]);
        assert!(c.access(&mut w, 'p') == vec![Effect::Activate(Part::PatternButton)]);
        // Apply only once something changed.
        assert!(c.access(&mut w, 'a').is_empty());
        w.props.choose(Part::Row(Which::Wallpaper, 1));
        relayout(&mut w);
        let (x, y) = centre(&w, Part::Apply);
        assert_eq!(c.mouse_down(&mut w, x, y), vec![Effect::Capture]);
        assert_eq!(c.mouse_up(&mut w, x, y), vec![Effect::Release, Effect::Activate(Part::Apply)]);
    }

    #[test]
    fn the_95_page_has_tile_and_center_and_two_lists() {
        let mut w = window(Era::Win95, Choice::plain());
        let mut c = Controller::default();
        c.key(&mut w, Key::Down, Mods::default());
        assert_eq!(w.props.shown.pattern.as_deref(), Some("Bricks"));
        c.access(&mut w, 'w');
        w.typed('s');
        assert_eq!(w.props.shown.wallpaper.as_deref(), Some("Setup"));
        c.access(&mut w, 't');
        assert_eq!(w.props.shown.show, Show::Tile);
        c.key(&mut w, Key::Right, Mods::default());
        assert_eq!((w.props.focus, w.props.shown.show), (Part::Center, Show::Center));
        // 95 never shows Stretch, even when told so.
        let w = window(Era::Win95, Choice { wallpaper: Some("Waves".into()), show: Show::Stretch, pattern: None });
        assert_eq!(w.props.shown.show, Show::Center);
    }

    #[test]
    fn the_display_list_opens_and_takes_an_entry() {
        let mut w = window(Era::Win98, Choice { wallpaper: Some("Clouds".into()), ..Choice::plain() });
        let mut c = Controller::default();
        c.access(&mut w, 'd');
        assert_eq!(w.props.focus, Part::ShowList);
        assert!(c.alt_key(&mut w, Key::Down).0);
        assert_eq!(w.props.drop, Some(0));
        c.key(&mut w, Key::Down, Mods::default());
        c.key(&mut w, Key::Down, Mods::default());
        assert_eq!(w.props.shown.show, Show::Center, "nothing taken while it is open");
        c.key(&mut w, Key::Enter, Mods::default());
        assert_eq!((w.props.drop, w.props.shown.show), (None, Show::Stretch));
        // Esc closes it as it was.
        c.key(&mut w, Key::F4, Mods::default());
        c.key(&mut w, Key::Up, Mods::default());
        c.key(&mut w, Key::Escape, Mods::default());
        assert_eq!((w.props.drop, w.props.shown.show), (None, Show::Stretch));
    }

    /// A person's own picture comes into the list by its name without the ending, selected: in 98
    /// (as its Reference PC showed) and 2000 at the end, in the order chosen; in 95 where its
    /// sorted list puts it. It stays while it is the choice or was chosen in this opening.
    #[test]
    fn a_persons_own_picture_takes_its_place_in_the_list() {
        let mut w = window(Era::Win98, Choice::plain());
        let me = "C:\\Pictures\\Garden.2024.jpg";
        w.props.add_own(me);
        let at = w.props.wallpaper_names.iter().position(|n| n == "Garden.2024").unwrap();
        assert_eq!((at, w.props.wallpaper_names[at - 1].as_str()), (21, "Waves"), "98: at the end");
        assert_eq!((w.props.selected(Which::Wallpaper), w.props.shown.wallpaper.as_deref()), (Some(at), Some(me)));
        assert_eq!(w.props.wallpaper_kinds[at], Kind::Picture);
        assert!(w.props.enabled(Part::Apply) && w.props.enabled(Part::ShowList));
        assert_eq!(w.props.to_read(), Some(display::PictureId::Own(me.into())));
        // Another entry chosen: the picture stays in the list (chosen in this opening).
        let mut c = Controller::default();
        c.key(&mut w, Key::Home, Mods::default());
        assert_eq!(w.props.shown.wallpaper, None);
        assert!(w.props.wallpaper_names.iter().any(|n| n == "Garden.2024"));
        // A second one chosen with Browse...: both listed; a BMP gets the bitmap's small picture.
        w.props.add_own("D:\\Old\\Aardvark.BMP");
        assert_eq!((w.props.wallpaper_names[21].as_str(), w.props.wallpaper_names[22].as_str()), ("Garden.2024", "Aardvark"), "in the order chosen");
        assert_eq!(w.props.wallpaper_kinds[22], Kind::Bitmap);
        assert_eq!(w.props.wallpaper_names.len(), 23);
        assert_eq!(w.props.selected(Which::Wallpaper), Some(22));
        // Chosen again: listed once, where it was.
        w.props.add_own(me);
        assert_eq!((w.props.wallpaper_names.len(), w.props.selected(Which::Wallpaper)), (23, Some(21)));
        // 2000 the same (PROVISIONAL); 95 by name among its own (PROVISIONAL).
        let mut w = window(Era::Win2000, Choice::plain());
        w.props.add_own("D:\\Old\\Aardvark.BMP");
        assert_eq!(w.props.wallpaper_names.last().map(String::as_str), Some("Aardvark"));
        let mut w = window(Era::Win95, Choice::plain());
        w.props.add_own(me);
        let at = w.props.wallpaper_names.iter().position(|n| n == "Garden.2024").unwrap();
        assert_eq!((w.props.wallpaper_names[at - 1].as_str(), w.props.wallpaper_names[at + 1].as_str()), ("Circles", "Houndstooth"));
        // A window opening on the look's own picture lists it, selected, nothing to apply.
        let w = window(Era::Win95, Choice { wallpaper: Some(me.into()), show: Show::Tile, pattern: None });
        assert_eq!(w.props.shown.wallpaper.as_deref(), Some(me));
        assert_eq!(w.props.wallpaper_names[w.props.selected(Which::Wallpaper).unwrap()], "Garden.2024");
        assert!(!w.props.enabled(Part::Apply));
        // A path is never taken for one of Windows' names, nor the other way round.
        let mut w = window(Era::Win98, Choice::plain());
        w.props.add_own("Forest");
        assert_eq!(w.props.shown.wallpaper, None);
        // The monitor's picture is taken only for what it shows.
        w.props.add_own(me);
        let p = std::sync::Arc::new(display::Picture { width: 2, height: 2, pixels: vec![0xFF00_0000; 4] });
        w.props.set_read(display::PictureId::Own("C:\\other.png".into()), Some(p.clone()));
        assert!(w.props.read_now().is_none());
        w.props.set_read(display::PictureId::Own(me.into()), Some(p.clone()));
        assert!(w.props.read_now().is_some() && w.props.has_read(&display::PictureId::Own(me.into())));
        // Only its small copies are kept, not the picture (a photo may be large).
        assert_eq!(std::sync::Arc::strong_count(&p), 1);
    }

    /// The Effects page's window: 98's or 2000's own icons, Outlook Express already taken off.
    fn effects_window(era: Era) -> DisplayWindow {
        let mut props = DisplayProperties::new(era, Choice::plain());
        let icons = crate::desktop_icons::own_icon_list(era, false).into_iter().map(|s| (s, s != System::OutlookExpress)).collect();
        props.set_icons(icons);
        let (r, b) = fonts();
        let mut w = DisplayWindow::new(props, &Fonts { regular: &r, bold: &b });
        let tab = w.rect(Part::Tab(1)).expect("the Effects tab");
        let mut c = Controller::default();
        c.mouse_down(&mut w, tab.x + 4, tab.y + 4);
        c.mouse_up(&mut w, tab.x + 4, tab.y + 4);
        relayout(&mut w);
        w
    }

    #[test]
    fn the_effects_page_is_98s_and_2000s_own_and_95_has_none() {
        // 95 had no Effects page: nothing is added (each look stays pure).
        let mut p = DisplayProperties::new(Era::Win95, Choice::plain());
        p.set_icons(vec![(System::MyComputer, true)]);
        assert_eq!((p.pages.clone(), p.effects.is_some()), (vec![Page::Background], false));
        // Without the desktop's icons (Bevel95's desktop off) only Background shows.
        assert_eq!(DisplayProperties::new(Era::Win98, Choice::plain()).pages, vec![Page::Background]);
        for era in [Era::Win98, Era::Win2000] {
            let w = effects_window(era);
            assert_eq!(w.props.pages, vec![Page::Background, Page::Effects]);
            assert_eq!((w.props.current_page(), w.props.focus), (Page::Effects, Part::IconList), "it comes up with the keyboard in the list");
            // The two tabs keep the originals' metrics: side by side from the left, the chosen one larger.
            let (r, b) = fonts();
            let both = Fonts { regular: &r, bold: &b };
            let font = dialog_font(era, &both);
            let tabs = w.props.tabs(font);
            assert_eq!(tabs[0].x, TAB_X);
            assert_eq!(tabs[1].x, tabs[0].right());
            assert_eq!(tabs[1].w, font.measure("Effects") + 2 * TAB_PAD);
            // The template's places (dialog units from the page's origin).
            assert_eq!(w.rect(Part::IconList), Some(Rect::new(36, 79, 332, 91)));
            let y = if era == Era::Win98 { 179 } else { 176 };
            assert_eq!(w.rect(Part::ToggleIcon), Some(Rect::new(180, y, 90, 24)));
            assert_eq!(w.rect(Part::ShowAll), Some(Rect::new(277, y, 90, 24)));
            assert_eq!(w.rect(Part::Ok), Some(Rect::new(158, 415, 75, 23)));
            // No Background part is there to click.
            assert!(w.rect(Part::Browse).is_none() && w.rect(Part::List(Which::Wallpaper)).is_none());
            assert_eq!(w.tab_stops(), vec![Part::Tab(1), Part::IconList, Part::ToggleIcon, Part::ShowAll, Part::Ok, Part::Cancel]);
            // The other page's controls are there again on Background.
            let mut w = w;
            let tab = w.rect(Part::Tab(0)).unwrap();
            let mut c = Controller::default();
            c.mouse_down(&mut w, tab.x + 4, tab.y + 4);
            relayout(&mut w);
            assert!(w.rect(Part::Browse).is_some() && w.rect(Part::IconList).is_none());
        }
    }

    #[test]
    fn the_icon_list_keys_move_the_selection_and_scroll_it_into_view() {
        let mut w = effects_window(Era::Win98);
        let mut c = Controller::default();
        let e = |w: &DisplayWindow| w.props.effects.clone().unwrap();
        assert_eq!((e(&w).sel, e(&w).left), (0, 0));
        assert_eq!(e(&w).icons.len(), 6);
        c.key(&mut w, Key::Right, Mods::default());
        assert_eq!(e(&w).sel, 1);
        c.key(&mut w, Key::End, Mods::default());
        // The last cell's right edge at the list's right edge: 5 * 75 + 71 - 328 = 118.
        assert_eq!((e(&w).sel, e(&w).left), (5, 118));
        c.key(&mut w, Key::Right, Mods::default());
        assert_eq!(e(&w).sel, 5, "no further");
        c.key(&mut w, Key::Left, Mods::default());
        c.key(&mut w, Key::Left, Mods::default());
        assert_eq!(e(&w).sel, 3);
        c.key(&mut w, Key::Home, Mods::default());
        assert_eq!((e(&w).sel, e(&w).left), (0, 0));
        c.key(&mut w, Key::Up, Mods::default());
        assert_eq!(e(&w).sel, 0, "one row: nothing above");
        // A first letter: the next icon whose name starts with it.
        w.typed('w');
        assert_eq!(e(&w).icons[e(&w).sel], System::WindowsExplorer);
        // A click on an icon selects it.
        relayout(&mut w);
        let r = w.rect(Part::Icon(1)).expect("My Documents shows");
        c.mouse_down(&mut w, r.x + 2, r.y + 2);
        assert_eq!(e(&w).sel, 1);
        // The scroll bar's right button moves the list without moving the selection.
        let right = w.rect(Part::IconScroll(Bar::Down)).expect("six icons are wider than the list");
        let before = e(&w).left;
        c.mouse_down(&mut w, right.x + 4, right.y + 4);
        c.mouse_up(&mut w, right.x + 4, right.y + 4);
        assert_eq!((e(&w).sel, e(&w).left), (1, before + effects::LINE));
    }

    #[test]
    fn hide_and_show_wait_for_apply_or_ok_and_the_button_follows_the_selection() {
        let mut w = effects_window(Era::Win2000);
        let mut c = Controller::default();
        let e = |w: &DisplayWindow| w.props.effects.clone().unwrap();
        assert!(!w.props.enabled(Part::Apply), "nothing changed yet");
        assert_eq!(e(&w).toggle_label(), "Hide I&con");
        assert!(w.props.enabled(Part::ShowAll), "Outlook Express is taken off");
        // Alt+C on My Documents (2000's first): taken off on the page only.
        assert!(c.access(&mut w, 'c').is_empty(), "the page acts itself; nothing reaches the host");
        assert!(!e(&w).shown[0]);
        assert_eq!(e(&w).toggle_label(), "Show I&con");
        assert!(w.props.enabled(Part::Apply));
        // Apply hands on only the changes, once.
        assert_eq!(w.props.apply_icons(), (vec![], vec![System::MyDocuments]));
        assert!(!w.props.enabled(Part::Apply));
        assert_eq!(w.props.apply_icons(), (vec![], vec![]));
        // A double click on My Computer takes it off too; Show All puts every icon back.
        relayout(&mut w);
        let r = w.rect(Part::Icon(1)).unwrap();
        assert_eq!(w.double_click(r.x + 2, r.y + 2), Some(Vec::new()));
        assert_eq!((e(&w).sel, e(&w).shown[1]), (1, false));
        relayout(&mut w);
        let all = w.rect(Part::ShowAll).unwrap();
        c.mouse_down(&mut w, all.x + 5, all.y + 5);
        assert!(c.mouse_up(&mut w, all.x + 5, all.y + 5).iter().all(|e| !matches!(e, Effect::Activate(_))));
        assert!(e(&w).shown.iter().all(|&on| on));
        assert!(!w.props.enabled(Part::ShowAll));
        assert_eq!(w.props.apply_icons(), (vec![System::MyDocuments, System::OutlookExpress], vec![]));
        // OK and Cancel reach the host (OK applies, Cancel leaves the desktop as it is).
        assert!(c.key(&mut w, Key::Enter, Mods::default()) == vec![Effect::Activate(Part::Ok)]);
        assert!(c.key(&mut w, Key::Escape, Mods::default()) == vec![Effect::Activate(Part::Cancel)]);
        // The Background page's choice is not touched by the Effects page.
        assert!(!w.props.background_changed());
    }

    #[test]
    fn an_icon_taken_off_is_drawn_faded() {
        let w = effects_window(Era::Win98);
        let (r, b) = fonts();
        let fonts = Fonts { regular: &r, bold: &b };
        let paint = |w: &DisplayWindow| {
            let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0);
            w.paint(&mut fb, &crate::theme::WIN98, &fonts);
            fb
        };
        // My Documents (the second icon) shown, then taken off.
        let mut w = w;
        let shown = paint(&w);
        w.props.effects.as_mut().unwrap().shown[1] = false;
        let faded = paint(&w);
        let pic = Rect::new(38 + CELL_FOR_TEST + 21, 81 + 2, 32, 32);
        let differ = |a: &Framebuffer, b: &Framebuffer| (pic.y..pic.bottom()).flat_map(|y| (pic.x..pic.right()).map(move |x| (x, y))).filter(|&(x, y)| a.get(x, y) != b.get(x, y)).count();
        assert!(differ(&shown, &faded) > 100, "its picture is faded");
        // Every faded pixel is lighter (half the picture, half the list's white).
        for y in pic.y..pic.bottom() {
            for x in pic.x..pic.right() {
                let (a, b) = (shown.get(x, y), faded.get(x, y));
                assert!((b & 0xFF) >= (a & 0xFF), "({x},{y})");
            }
        }
    }

    const CELL_FOR_TEST: i32 = crate::desktop_icons::CELL;

    #[test]
    fn the_pattern_window_hands_back_its_choice() {
        use crate::display::pattern::PatternWindow;
        let mut p = PatternWindow::new(Era::Win98, None);
        assert_eq!(p.chosen(), None);
        let mut c = Controller::default();
        c.key(&mut p, Key::Down, Mods::default());
        assert_eq!(p.chosen().as_deref(), Some("Bricks"));
        p.typed('w');
        assert_eq!(p.chosen().as_deref(), Some("Waffle's Revenge"));
        assert!(c.key(&mut p, Key::Enter, Mods::default()) == vec![Effect::Activate(crate::display::pattern::Part::Ok)]);
        let p = PatternWindow::new(Era::Win2000, Some("Weave"));
        assert_eq!(p.chosen().as_deref(), Some("Weave"));
        // The page takes it: the pattern shows on the monitor and Apply turns on.
        let mut w = window(Era::Win2000, Choice::plain());
        w.props.set_pattern(p.chosen());
        assert_eq!(w.props.shown.pattern.as_deref(), Some("Weave"));
        assert!(w.props.enabled(Part::Apply));
    }

    /// The Screen Saver page (2026-12-16): the second tab in every look (XP's too),
    /// the look's savers with "(None)" first, Settings and Preview grayed at "(None)"
    /// and reaching the host once a saver is chosen, the wait and the opt-in check
    /// box waiting for Apply, and the preview rectangle on the monitor's screen.
    #[test]
    fn the_screen_saver_page_chooses_and_waits_for_apply() {
        use crate::screensaver::SaverId;
        for era in Era::ALL {
            let mut w = window(era, Choice::plain());
            let saver_era = SaverEra::from_look(era, crate::theme::BarStyle::Classic);
            w.props.set_saver_page(saver_era, SaverChoice::default());
            w.props.set_colors(Depth::TrueColor);
            assert_eq!(w.props.pages, [Page::Background, Page::ScreenSaver, Page::Settings], "{era:?}");
            relayout(&mut w);
            let (x, y) = centre(&w, Part::Tab(1));
            let mut c = Controller::default();
            c.mouse_down(&mut w, x, y);
            c.mouse_up(&mut w, x, y);
            assert_eq!((w.props.current_page(), w.props.focus), (Page::ScreenSaver, Part::SaverList), "{era:?}");
            assert!(!w.props.enabled(Part::SaverSettings) && !w.props.enabled(Part::SaverPreview));
            assert!(!w.props.enabled(Part::Apply));
            // Down through the closed list: a saver at once on the page, Apply usable.
            w.key(Key::Down, Mods::default());
            assert!(w.props.saver.as_ref().unwrap().chosen().is_some());
            assert!(w.props.enabled(Part::SaverSettings) && w.props.enabled(Part::Apply));
            // Settings and Preview reach the host.
            relayout(&mut w);
            for part in [Part::SaverSettings, Part::SaverPreview] {
                let (x, y) = centre(&w, part);
                c.mouse_down(&mut w, x, y);
                assert!(c.mouse_up(&mut w, x, y).contains(&Effect::Activate(part)), "{era:?} {part:?}");
            }
            // The wait by its up button and by typing; the opt-in by Space.
            let (x, y) = centre(&w, Part::SaverWaitUp);
            c.mouse_down(&mut w, x, y);
            c.mouse_up(&mut w, x, y);
            assert_eq!(w.props.saver.as_ref().unwrap().shown.wait_minutes, 11);
            w.props.focus = Part::SaverRegister;
            w.space();
            assert!(w.props.saver.as_ref().unwrap().shown.registered);
            // Apply hands the choice and its registration change to the host, once.
            let (choice, registration) = w.props.apply_saver().unwrap();
            assert!(registration && choice.registered && choice.wait_minutes == 11);
            assert!(w.props.apply_saver().is_none() && !w.props.enabled(Part::Apply));
            // The preview stands on the monitor's screen.
            let r = w.props.saver_preview_rect();
            assert_eq!((r.w, r.h), (152, 112), "{era:?}");
        }
        // XP: Desktop, then Screen Saver with XP's savers.
        let mut w = xp_window(Choice::plain());
        w.props.set_saver_page(SaverEra::WinXp, SaverChoice { chosen: Some(SaverId::Pipes), wait_minutes: 10, registered: false });
        assert_eq!(w.props.pages, [Page::Desktop, Page::ScreenSaver]);
        relayout(&mut w);
        let (x, y) = centre(&w, Part::Tab(1));
        let mut c = Controller::default();
        c.mouse_down(&mut w, x, y);
        c.mouse_up(&mut w, x, y);
        assert_eq!(w.props.current_page(), Page::ScreenSaver);
        assert_eq!(w.props.saver.as_ref().unwrap().names(), ["(None)", "Mystify", "3D Pipes", "3D Text"]);
        assert!(w.props.enabled(Part::SaverPreview));
        // It paints (the page, its controls, the black monitor screen).
        let (r, b) = fonts();
        let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0);
        w.paint(&mut fb, crate::theme::theme(Era::Win2000), &Fonts { regular: &r, bold: &b });
        let preview = w.props.saver_preview_rect();
        assert_eq!(fb.get(preview.x + 4, preview.y + 4), rgb(0x000000));
    }
}
