//! Internet Explorer, a first pass (the owner, 2026-11-27: "4 in 98, and 5 in 2000"): IE 4.01 SP1's
//! window in the Windows 98 look, IE 5.01 SP4's in the Windows 2000 look, measured on the owner's
//! Reference PCs (`private/probes/ie/survey.md`; captures `<era>-truecolor-ie-*`). Under the 95 look
//! it shows the 98 one for now (PROVISIONAL: Windows 95's own was IE 3, nothing Bevel95 paints yet).
//!
//! Bevel95 paints the whole frame; the page inside is a real web engine's window, laid over the
//! sunken pane by the program (`view_rect`). The frame is the folder window's (98's and 2000's
//! folder windows ARE Internet Explorer's frame, survey part 5): the rebar with its menu band, logo
//! box, toolbar and address bands (`folder::explorer::browser_layout`, `paint`), the address combo
//! box and its typing (`folder::address::Field`), 2000's Go button; what differs is the browser's
//! own: its buttons (Back, Forward, Stop, Refresh, Home: `art`), the Links band collapsed at the
//! address row's end, the status bar's parts (98: the text, a progress part of 148, three of 22 and
//! the zone of 290; 2000: the text, two of 22, the zone of 151), the logo turning while a page loads
//! (`tick`), the title "<page title> - Microsoft Internet Explorer" and the menus (`menus`).
//!
//! Favorites and the Links band's list work (`favorites`, `menus`: Add to Favorites, the
//! favorites in the menu flat, the Links band opening its folder's pages as a list), and the
//! program keeps a history of visits (`history`). Left out still (survey part 9): Search,
//! Channels, Fullscreen, Mail, Print and Edit on the toolbar, the lists beside Back and
//! Forward and below the address, the Links band's own buttons in the band (it stays collapsed
//! and opens the list), Organize Favorites' window, and the Explorer Bars (History's among
//! them: the visits are kept, their bar is not painted yet).

pub mod art;
pub mod context;
pub mod error;
pub mod favorites;
pub mod history;
pub mod history_window;
pub mod menus;
pub mod nav;
pub mod nav_stack;
pub mod organize;
pub mod remembered;
pub mod scroll;
pub mod tabs;
pub mod version;

use crate::fb::{Framebuffer, Icon, Rect};
use crate::folder::address::{EditKey, Field};
use crate::folder::explorer::{self, Chrome, Tool};
use crate::kit::{Button, Effect, Form, Key, Mods, Pointer, Press};
use crate::paint::Menu;
use crate::text::{Font, Fonts};
use crate::theme::{BarStyle, Era, Theme};
use crate::window::{self, TitleButton};
use menus::{Command, MenuState};
use version::IeVersion;
use nav::Nav;
use scroll::{Bar, PageScroll, ScrollPart};

/// The parts of the window the mouse and keys act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Minimize,
    Maximize,
    Close,
    Icon,
    /// A menu bar title.
    Menu(usize),
    Tool(Tool),
    /// The little arrow beside Back or Forward (its list is not in this pass).
    Arrow(Tool),
    /// The address combo box's text, and its arrow button (its list is not in this pass).
    Address,
    AddressList,
    /// 2000's Go button.
    Go,
    Links,
    /// A part of the page's classic scroll bars (`scroll`).
    Bar(ScrollPart),
    /// A tab of IE 7/8's strip, its close box, the new-tab button, the favorites star (`tabs`).
    Tab(usize),
    TabClose(usize),
    NewTab,
    FavoritesStar,
    /// A menu command from the keyboard (Ctrl+H, Ctrl+D, Ctrl+T, Ctrl+W).
    Command(Command),
}

/// A scroll bar's arrow or track held down: it repeats while held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    part: ScrollPart,
    /// Where the pointer is (a held track stops once the thumb reaches it).
    at: (i32, i32),
    ticks: u32,
}

/// The rows between the page's sunken edge and the frame with the status bar on: 2 of face, then
/// the parts (18 rows, sunken by one; `*-truecolor-ie-page-local`, windows 600x411).
const STATUS_ROWS: i32 = 20;
const PART_H: i32 = 18;

/// The status bar's fixed parts after the text (98: progress, three icon parts, the zone; 2000:
/// two icon parts and the zone).
fn fixed_parts(version: IeVersion) -> &'static [i32] {
    version.status_parts()
}

/// The window.
#[derive(Clone, Debug)]
pub struct BrowserWindow {
    pub era: Era,
    /// Which Internet Explorer this look wears (`version`): IE 6 under XP, IE 7/8 with tabs
    /// and the Aero frame under Vista/7.
    pub version: IeVersion,
    /// IE 7/8's tabs (one tab, unused, in the earlier versions).
    pub tabs: tabs::Tabs,
    /// The pages this window has been to, for Back's and Forward's lists (`nav_stack`).
    pub stack: nav_stack::NavStack,
    /// The addresses typed and sent, for the address box's list.
    pub typed: nav_stack::TypedAddresses,
    hot_tab: Option<usize>,
    size: (i32, i32),
    maximized: bool,
    active: bool,
    title: String,
    icon: Icon,
    chrome: Chrome,
    bar: explorer::State,
    pressed: Option<Part>,
    /// The menu title chosen from the keyboard or whose menu is open.
    chosen: Option<usize>,
    menu_open: bool,
    by_keyboard: bool,
    pub field: Field,
    nav: Nav,
    /// The favorites as the menu and the Links band show them (the program's copy, handed in
    /// when the window opens and after an Add: `favorites`).
    pub favorites: favorites::Favorites,
    pub status_bar: bool,
    /// The logo's frame now (0: at rest).
    logo: usize,
    /// Words shown in the page's pane when no web engine shows the page.
    note: Option<String>,
    font: Option<Font>,
    /// Shift held at the last press of the left button (Shift+click in the address bar).
    shift_press: bool,
    /// View > Classic Scroll Bars (on unless switched off).
    pub classic: bool,
    /// What the page last reported of its scrolling (`None`: nothing yet: the bar idle).
    scroll: Option<PageScroll>,
    /// Where the page is to be scrolled, for the program to ask the engine (`take_scroll_request`).
    scroll_request: Option<(i64, i64)>,
    held: Option<Held>,
    /// The thumb held: which, where along the bar it was grabbed, and the page's place then.
    grab: Option<(ScrollPart, i32, i64)>,
}

impl BrowserWindow {
    /// The browser's look under the bar's `era`: 98's under 95 (PROVISIONAL, above).
    pub fn era_for(era: Era) -> Era {
        if era == Era::Win95 { Era::Win98 } else { era }
    }

    /// A window `size` big (1x pixels, frame included).
    pub fn new(era: Era, size: (i32, i32)) -> BrowserWindow {
        let era = Self::era_for(era);
        let mut w = BrowserWindow {
            era,
            version: IeVersion::of(era, BarStyle::Classic),
            tabs: tabs::Tabs::default(),
            stack: nav_stack::NavStack::default(),
            typed: nav_stack::TypedAddresses::default(),
            hot_tab: None,
            size,
            maximized: false,
            active: true,
            title: String::new(),
            icon: art::picture(era, "title").unwrap_or_else(|| Icon { width: 16, height: 16, pixels: vec![0; 256] }),
            chrome: Chrome::default(),
            bar: explorer::State::default(),
            pressed: None,
            chosen: None,
            menu_open: false,
            by_keyboard: false,
            field: Field::default(),
            nav: Nav::default(),
            favorites: favorites::Favorites::default(),
            status_bar: true,
            logo: 0,
            note: None,
            font: None,
            shift_press: false,
            classic: true,
            scroll: None,
            scroll_request: None,
            held: None,
            grab: None,
        };
        w.followed();
        w
    }

    /// The program's 16x16 picture (its title bar and taskbar button).
    pub fn icon(&self) -> &Icon {
        &self.icon
    }

    fn frame(&self) -> i32 {
        window::sizable_border(self.maximized)
    }

    /// The look changed, bar style and all: IE 6 under XP, IE 7 under Vista, IE 8 under 7,
    /// with their menus, tabs and frame (`version`).
    pub fn set_look(&mut self, era: Era, style: BarStyle) {
        self.version = IeVersion::of(era, style);
        self.set_era(era);
    }

    /// The look changed: the new look's frame, pictures and menus.
    pub fn set_era(&mut self, era: Era) {
        self.era = Self::era_for(era);
        if let Some(icon) = art::picture(self.era, "title") {
            self.icon = icon;
        }
        self.bar = explorer::State::default();
        self.chosen = None;
        self.fit();
        self.followed();
    }

    /// Windows gave the window a new size (or maximized or restored it).
    pub fn resized(&mut self, size: (i32, i32), maximized: bool) {
        self.size = size;
        self.maximized = maximized;
        self.fit();
    }

    fn fit(&mut self) {
        if let Some(font) = &self.font {
            self.chrome = explorer::browser_layout(self.era, self.size.0, self.frame(), font, menus::titles_version(self.version));
        }
    }

    /// IE 7/8's tab strip, between the address band and the page.
    pub fn strip_rect(&self) -> Option<Rect> {
        self.version.has_tabs().then(|| {
            let f = self.frame();
            Rect::new(f, self.chrome.list_top(), self.size.0 - 2 * f, tabs::STRIP_H)
        })
    }

    /// The page's pane with its 2-pixel sunken edge.
    pub fn page(&self) -> Rect {
        let f = self.frame();
        let top = self.chrome.list_top() + if self.version.has_tabs() { tabs::STRIP_H } else { 0 };
        let bottom = self.size.1 - f - if self.status_bar { STATUS_ROWS } else { 0 };
        Rect::new(f, top, self.size.0 - 2 * f, (bottom - top).max(0))
    }

    /// Inside the pane's sunken edge.
    fn inner(&self) -> Rect {
        let p = self.page();
        Rect::new(p.x + 2, p.y + 2, (p.w - 4).max(0), (p.h - 4).max(0))
    }

    /// The page's classic scroll bars (vertical, horizontal) inside the pane's edge, where IE had
    /// them: the vertical one always (idle while the page fits), the horizontal one while the page
    /// is wider than the view; none with Classic Scroll Bars off.
    pub fn bars(&self) -> (Option<Bar>, Option<Bar>) {
        if !self.classic {
            return (None, None);
        }
        let i = self.inner();
        if i.w < 2 * scroll::BAR || i.h < 2 * scroll::BAR {
            return (None, None);
        }
        let across = self.scroll.is_some_and(|s| s.can_h());
        let v = Bar { rect: Rect::new(i.right() - scroll::BAR, i.y, scroll::BAR, i.h - if across { scroll::BAR } else { 0 }), vertical: true };
        let h = across.then(|| Bar { rect: Rect::new(i.x, i.bottom() - scroll::BAR, i.w - scroll::BAR, scroll::BAR), vertical: false });
        (Some(v), h)
    }

    /// Where the web engine's window goes: inside the pane's edge, beside and above the classic
    /// bars (1x pixels of the window).
    pub fn view_rect(&self) -> Rect {
        let i = self.inner();
        match self.bars() {
            (Some(v), h) => Rect::new(i.x, i.y, (v.rect.x - i.x).max(0), (h.map_or(i.bottom(), |h| h.rect.y) - i.y).max(0)),
            _ => i,
        }
    }

    /// What the page reported of its scrolling (the bars follow; the view may change size when the
    /// horizontal bar comes or goes).
    pub fn set_scroll(&mut self, s: Option<PageScroll>) {
        self.scroll = s;
    }

    pub fn page_scroll(&self) -> Option<PageScroll> {
        self.scroll
    }

    /// View > Classic Scroll Bars.
    pub fn toggle_classic(&mut self) {
        self.classic = !self.classic;
        self.held = None;
        self.grab = None;
        if !self.classic {
            self.scroll = None;
        }
    }

    /// Where the page should be scrolled to now, once (the program asks the engine).
    pub fn take_scroll_request(&mut self) -> Option<(i64, i64)> {
        self.scroll_request.take()
    }

    /// Scrolls to (x, y) (kept in the page): asked of the engine, and shown at once.
    fn scroll_to(&mut self, x: i64, y: i64) {
        if let Some(s) = &mut self.scroll {
            let (x, y) = s.clamped(x, y);
            if (x, y) != (s.x, s.y) {
                s.x = x;
                s.y = y;
                self.scroll_request = Some((x, y));
            }
        }
    }

    /// One step of a bar's arrow or track.
    fn scroll_step(&mut self, part: ScrollPart) {
        let Some(s) = self.scroll else { return };
        let (dx, dy) = match part {
            ScrollPart::Up => (0, -scroll::LINE),
            ScrollPart::Down => (0, scroll::LINE),
            ScrollPart::PageUp => (0, -s.view_h.max(1)),
            ScrollPart::PageDown => (0, s.view_h.max(1)),
            ScrollPart::Left => (-scroll::LINE, 0),
            ScrollPart::Right => (scroll::LINE, 0),
            ScrollPart::PageLeft => (-s.view_w.max(1), 0),
            ScrollPart::PageRight => (s.view_w.max(1), 0),
            ScrollPart::ThumbV | ScrollPart::ThumbH => (0, 0),
        };
        self.scroll_to(s.x + dx, s.y + dy);
    }

    /// The bar a part belongs to, and its page numbers (place, shown, whole).
    fn bar_of(&self, part: ScrollPart) -> Option<(Bar, i64, i64, i64)> {
        let s = self.scroll.unwrap_or_default();
        let (v, h) = self.bars();
        if part.vertical() { v.map(|b| (b, s.y, s.view_h, s.doc_h)) } else { h.map(|b| (b, s.x, s.view_w, s.doc_w)) }
    }

    fn bar_part_at(&self, x: i32, y: i32) -> Option<ScrollPart> {
        let s = self.scroll.unwrap_or_default();
        let (v, h) = self.bars();
        v.and_then(|b| b.hit(x, y, s.y, s.view_h, s.doc_h)).or_else(|| h.and_then(|b| b.hit(x, y, s.x, s.view_w, s.doc_w)))
    }

    /// Whether a held track's part is still where the pointer is (the thumb has not reached it).
    fn still_under(&self, held: &Held) -> bool {
        match held.part {
            ScrollPart::PageUp | ScrollPart::PageDown | ScrollPart::PageLeft | ScrollPart::PageRight => {
                self.bar_part_at(held.at.0, held.at.1) == Some(held.part)
            }
            _ => true,
        }
    }

    /// Words for the page's pane when no engine shows the page (`None`: one does).
    pub fn set_note(&mut self, note: Option<String>) {
        self.note = note;
    }

    pub fn nav(&self) -> &Nav {
        &self.nav
    }

    /// Changes what is known of the page; the title and the address bar follow.
    pub fn with_nav(&mut self, f: impl FnOnce(&mut Nav)) {
        f(&mut self.nav);
        self.followed();
    }

    /// The title, the address and the buttons follow the page.
    fn followed(&mut self) {
        self.title = self.nav.window_title();
        self.tabs.follow(&self.nav.title, &self.nav.source);
        self.stack.visited(&self.nav.source, &self.nav.title);
        let address = self.nav.address();
        if self.field.place_text != address || self.field.text.is_empty() && !address.is_empty() {
            self.field.place_known(&address);
        }
        self.bar.grayed.clear();
        if !self.nav.can_back {
            self.bar.grayed.push(Tool::Back);
        }
        if !self.nav.can_forward {
            self.bar.grayed.push(Tool::Forward);
        }
        if !self.nav.loading {
            self.logo = 0;
        }
    }

    /// The logo's timer (about 47 ms, IE 5's measured rate; PROVISIONAL for IE 4, never caught
    /// turning): the next frame while a page loads, the resting one after. True if it changed.
    pub fn tick(&mut self) -> bool {
        let mut changed = false;
        // A held arrow or track repeats after about half a second, every tick then.
        if let Some(mut h) = self.held {
            h.ticks += 1;
            self.held = Some(h);
            if h.ticks >= scroll::REPEAT_AFTER && self.still_under(&h) {
                self.scroll_step(h.part);
                changed = true;
            }
        }
        changed
            | if self.nav.loading {
                self.logo = (self.logo + 1) % art::logo_frames(self.era);
                true
            } else {
                std::mem::take(&mut self.logo) != 0
            }
    }

    pub fn logo_frame(&self) -> usize {
        self.logo
    }

    /// What the address bar's text asks for (the typed address, trimmed).
    pub fn typed_address(&self) -> String {
        self.field.text.trim().to_string()
    }

    /// The typed address was sent (Enter, Go): the address bar lets go of the keyboard (the page
    /// takes it) and shows the page's address from now on, as the page arrives.
    pub fn address_sent(&mut self) {
        let typed = self.typed_address();
        self.typed.sent(&typed);
        self.field.blur();
        self.field.edited = false;
    }

    pub fn toggle_status_bar(&mut self) {
        self.status_bar = !self.status_bar;
    }

    fn menu_state(&self) -> MenuState {
        MenuState {
            status_bar: self.status_bar,
            classic_scroll_bars: self.classic,
            can_back: self.nav.can_back,
            can_forward: self.nav.can_forward,
            can_add_favorite: !self.nav.at_home() && favorites::usable_url(&self.nav.source),
        }
    }

    /// The right-click menu for `target` (`context`), as this window's look shows it.
    pub fn context_menu(&self, target: context::Target, offered: Vec<String>, by_keyboard: bool) -> (Menu, Vec<Option<context::Action>>) {
        let state = context::MenuState { can_back: self.nav.can_back, can_forward: self.nav.can_forward, offered };
        let (mut m, actions) = context::menu(self.era, target, &state);
        m.show_keys = self.era != Era::Win2000 || by_keyboard;
        (m, actions)
    }

    // The menu bar, for the platform's menu tracking (`winkit::menu::MenuBar`).

    pub fn title_rect(&self, title: usize) -> Option<Rect> {
        self.chrome.titles.get(title).copied()
    }

    pub fn menu(&self, title: usize) -> (Era, Menu) {
        let mut m = menus::menu_version(self.version, title, self.menu_state(), &self.favorites);
        m.show_keys = self.era != Era::Win2000 || self.by_keyboard;
        m.dotted_disabled_keys = false;
        (self.era, m)
    }

    pub fn show_menu(&mut self, title: Option<usize>) {
        self.chosen = title;
        self.menu_open = title.is_some();
        if title.is_none() {
            self.by_keyboard = false;
            self.bar.show_keys = false;
        }
    }

    pub fn back_to_bar(&mut self, title: usize) {
        self.chosen = Some(title);
        self.menu_open = false;
        self.by_keyboard = true;
        self.bar.show_keys = true;
    }

    pub fn reached_by_keyboard(&mut self, by_keyboard: bool) {
        self.by_keyboard = by_keyboard;
    }

    pub fn command_at(&self, title: usize, row: usize) -> Option<Command> {
        menus::command_at_version(self.version, title, row, &self.favorites)
    }

    /// Opens a tab (IE 7/8) and brings it to the front; its place, or `None` where there are
    /// no tabs or no room. The host goes to the start page in it.
    pub fn open_tab(&mut self) -> Option<usize> {
        if !self.version.has_tabs() {
            return None;
        }
        self.tabs.open()
    }

    /// Brings tab `i` to the front; the address to go to in it, if it changed.
    pub fn select_tab(&mut self, i: usize) -> Option<String> {
        self.tabs.select(i).then(|| self.tabs.active_tab().url.clone())
    }

    /// Closes tab `i` (`tabs::Close::Last`: the window closes, as IE's did).
    pub fn close_tab(&mut self, i: usize) -> tabs::Close {
        self.tabs.close(i)
    }

    /// Whether a toolbar button can be used now.
    pub fn tool_enabled(&self, tool: Tool) -> bool {
        match tool {
            Tool::Back => self.nav.can_back,
            Tool::Forward => self.nav.can_forward,
            _ => true,
        }
    }

    fn title_button(part: Part) -> Option<TitleButton> {
        match part {
            Part::Minimize => Some(TitleButton::Minimize),
            Part::Maximize => Some(TitleButton::Maximize),
            Part::Close => Some(TitleButton::Close),
            _ => None,
        }
    }

    fn icon_rect(&self) -> Rect {
        let f = self.frame();
        Rect::new(f + 2, f + 1, 16, 16)
    }

    /// The status bar's parts: the text's first, the zone's last.
    pub fn status_parts(&self) -> Vec<Rect> {
        let f = self.frame();
        let (w, h) = self.size;
        let y = h - f - (STATUS_ROWS - 2);
        let fixed = fixed_parts(self.version);
        let total: i32 = fixed.iter().sum::<i32>() + 2 * fixed.len() as i32;
        let text_w = (w - 2 * f - total).max(0);
        let mut parts = vec![Rect::new(f, y, text_w, PART_H)];
        let mut x = f + text_w + 2;
        for &pw in fixed {
            parts.push(Rect::new(x, y, pw, PART_H));
            x += pw + 2;
        }
        parts
    }

    fn paint_status(&self, fb: &mut Framebuffer, theme: &Theme, font: &Font) {
        let c = &theme.colors;
        let f = self.frame();
        let (w, h) = self.size;
        fb.fill(Rect::new(f, h - f - STATUS_ROWS, w - 2 * f, STATUS_ROWS), c.face);
        let grip_x = if self.maximized { w - f } else { w - f - 13 };
        let parts = self.status_parts();
        let last = parts.len() - 1;
        // Where a part's picture and words go inside its edge (as the folder window's zone).
        let (ix, tx) = if self.era == Era::Win2000 { (1, 21) } else { (2, 22) };
        for (k, part) in parts.iter().enumerate() {
            if part.w <= 0 || part.x >= grip_x + 13 {
                continue;
            }
            fb.frame(*part, c.shadow, c.highlight);
            let right = (part.right() - 1).min(grip_x - 2);
            let inner = Rect::new(part.x + 1, part.y + 1, (right - part.x - 1).max(0), PART_H - 2);
            let mut cell = Framebuffer::new(inner.w, inner.h, c.face);
            if k == 0 {
                if let Some(p) = art::picture(self.era, "st_page") {
                    crate::colors16::draw_picture(&mut cell, theme, &p, ix, 0);
                }
                font.draw(&mut cell, tx, 1, &self.nav.status_words(), c.text);
            } else if k == 1 && self.era == Era::Win98 && self.nav.progress > 0 {
                // PROVISIONAL: the progress part as Windows' progress bar of the day draws (chunks of
                // the selection color); IE 4's was never caught filling (no network on the PCs).
                let full = (inner.w - 2) * i32::from(self.nav.progress) / 100;
                let chunk = 6;
                let mut x = 1;
                while x + chunk <= full + 1 {
                    cell.fill(Rect::new(x, 1, chunk, inner.h - 2), c.menu_highlight);
                    x += chunk + 2;
                }
            } else if k == last && self.version.has_tabs() {
                // IE 7/8's zoom part, after the zone.
                font.draw(&mut cell, 6, 1, "100%", c.text);
            } else if k == if self.version.has_tabs() { last - 1 } else { last } {
                let picture = if self.nav.local() { "z_mycomputer" } else { "z_internet" };
                let words = self.version.zone_words(self.nav.local());
                // 2000's Internet zone picture was never captured (no network): its words alone.
                if let Some(p) = art::picture(self.era, picture) {
                    crate::colors16::draw_picture(&mut cell, theme, &p, ix, 0);
                }
                font.draw(&mut cell, tx, 1, words, c.text);
            }
            fb.blit(&cell, inner.x, inner.y);
        }
        if !self.maximized {
            crate::folder::paint_grip(fb, theme, w, h, f);
        }
    }

    fn open_menu_by_keyboard(&mut self, title: usize) -> Vec<Effect<Part>> {
        self.by_keyboard = true;
        self.bar.show_keys = true;
        vec![Effect::Activate(Part::Menu(title))]
    }

    fn title_rows(&self, y: i32) -> bool {
        let f = self.frame();
        (f..f + window::CAPTION_H).contains(&y)
    }
}

impl Form for BrowserWindow {
    type Part = Part;

    fn title(&self) -> &str {
        &self.title
    }

    fn size(&self) -> (i32, i32) {
        self.size
    }

    fn layout(&mut self, fonts: &Fonts) {
        if self.font.is_none() {
            self.font = Some(fonts.regular.clone());
        }
        self.fit();
    }

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let c = &theme.colors;
        let pressed = self.pressed.and_then(Self::title_button);
        window::paint_sizable_frame(fb, theme, fonts, self.era, &self.title, &self.icon, self.active, pressed, self.maximized);
        let mut bar = self.bar.clone();
        bar.chosen_title = self.chosen.filter(|_| self.menu_open || self.by_keyboard);
        if self.chosen.is_some() && !self.menu_open {
            bar.hot_title = self.chosen;
            bar.chosen_title = None;
        }
        if let Some(Part::Tool(t)) = self.pressed {
            bar.pressed_tool = Some(t);
        }
        bar.pressed_go = self.pressed == Some(Part::Go);
        explorer::paint(fb, theme, fonts, self.era, &self.chrome, menus::titles_version(self.version), &bar);
        // The logo turning: its frame over the resting picture, 8 into the black box.
        if self.logo != 0
            && let Some(p) = art::logo_frame(self.era, self.logo)
        {
            let t = self.chrome.throbber;
            crate::colors16::draw_picture(fb, theme, &p, t.x + art::LOGO_X, t.y);
        }
        if self.version.aero() {
            // The Aero frame by code: glass over the caption (the buttons keep their places,
            // redrawn by the frame painter's own rects being left alone at the right end) and
            // down the window's sides. PROVISIONAL colours (`tabs::glass`).
            let f = self.frame();
            let caption = Rect::new(f, f, self.size.0 - 2 * f, window::CAPTION_H);
            let buttons_x = window::sizable_button_rect(self.size.0, self.maximized, TitleButton::Minimize).x;
            tabs::paint_glass(fb, Rect::new(caption.x, caption.y, (buttons_x - caption.x - 2).max(0), caption.h));
            fb.draw_icon(&self.icon, f + 2, f + 1);
            fonts.bold.draw(fb, f + 22, f + 3, &self.title, tabs::glass::TITLE_TEXT);
            tabs::paint_glass(fb, Rect::new(0, 0, f, self.size.1));
            tabs::paint_glass(fb, Rect::new(self.size.0 - f, 0, f, self.size.1));
        }
        if let Some(strip) = self.strip_rect() {
            tabs::paint(fb, fonts.regular, &self.tabs, strip, self.hot_tab, self.pressed == Some(Part::NewTab));
        }
        let f = &self.field;
        let page_icon = art::picture(self.era, "s_page");
        let look = explorer::AddressLook {
            icon: page_icon.as_ref(),
            text: &f.text,
            selection: (f.focused && self.active).then(|| f.selection()),
            caret: (f.focused && self.active && f.caret_on).then_some(f.caret),
            list_open: false,
            scroll: f.fit(fonts.regular, self.chrome.combo_button.x - self.chrome.address_text_at().0),
        };
        explorer::paint_address(fb, theme, fonts, &self.chrome, &look);
        let page = self.page();
        if page.w > 4 && page.h > 4 {
            fb.frame(page, c.shadow, c.highlight);
            fb.frame(page.inset(1, 1, 1, 1), c.dark_shadow, c.light);
            let inside = self.view_rect();
            fb.fill(inside, crate::desktop_icons::WINDOW);
            if let Some(note) = &self.note {
                // One line each, 14 apart.
                let mut text = Framebuffer::new(inside.w, inside.h.min(60), crate::desktop_icons::WINDOW);
                for (k, line) in note.lines().enumerate() {
                    fonts.regular.draw(&mut text, 8, 8 + 14 * k as i32, line, crate::desktop_icons::WINDOW_TEXT);
                }
                fb.blit(&text, inside.x, inside.y);
            }
            // The page's classic scroll bars, and the face-colored corner where both meet.
            let s = self.scroll.unwrap_or_default();
            let held = self.held.map(|h| h.part).or(self.grab.map(|g| g.0));
            let (v, h) = self.bars();
            if let Some(v) = v {
                v.paint(fb, theme, s.y, s.view_h, s.doc_h, held);
            }
            if let Some(h) = h {
                h.paint(fb, theme, s.x, s.view_w, s.doc_w, held);
                if let Some(v) = v {
                    fb.fill(Rect::new(v.rect.x, h.rect.y, scroll::BAR, scroll::BAR), c.face);
                }
            }
        }
        if self.status_bar {
            self.paint_status(fb, theme, fonts.regular);
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        let w = self.size.0;
        for (part, button) in [(Part::Minimize, TitleButton::Minimize), (Part::Maximize, TitleButton::Maximize), (Part::Close, TitleButton::Close)] {
            if window::sizable_button_rect(w, self.maximized, button).contains(x, y) {
                return Some(part);
            }
        }
        if self.icon_rect().contains(x, y) {
            return Some(Part::Icon);
        }
        let ch = &self.chrome;
        if let Some(i) = ch.titles.iter().position(|r| r.contains(x, y)) {
            return Some(Part::Menu(i));
        }
        for b in &ch.buttons {
            if b.main.contains(x, y) {
                return Some(Part::Tool(b.tool));
            }
            if b.arrow.is_some_and(|a| a.contains(x, y)) {
                return Some(Part::Arrow(b.tool));
            }
        }
        if ch.combo_button.contains(x, y) {
            return Some(Part::AddressList);
        }
        if ch.combo.contains(x, y) {
            return Some(Part::Address);
        }
        if ch.go.is_some_and(|g| g.contains(x, y)) {
            return Some(Part::Go);
        }
        if ch.links.is_some_and(|l| l.contains(x, y)) {
            return Some(Part::Links);
        }
        if let Some(strip) = self.strip_rect()
            && let Some(hit) = self.tabs.hit(strip, x, y)
        {
            return Some(match hit {
                tabs::Hit::Tab(i) => Part::Tab(i),
                tabs::Hit::Close(i) => Part::TabClose(i),
                tabs::Hit::New => Part::NewTab,
                tabs::Hit::Star => Part::FavoritesStar,
            });
        }
        self.bar_part_at(x, y).map(Part::Bar)
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        let ch = &self.chrome;
        match part {
            Part::Minimize | Part::Maximize | Part::Close => {
                Self::title_button(part).map(|b| window::sizable_button_rect(self.size.0, self.maximized, b))
            }
            Part::Icon => Some(self.icon_rect()),
            Part::Menu(i) => ch.titles.get(i).copied(),
            Part::Tool(t) => ch.buttons.iter().find(|b| b.tool == t).map(|b| b.main),
            Part::Arrow(t) => ch.buttons.iter().find(|b| b.tool == t).and_then(|b| b.arrow),
            Part::Address => Some(ch.combo),
            Part::AddressList => Some(ch.combo_button),
            Part::Go => ch.go,
            Part::Links => ch.links,
            Part::Bar(p) => self.bar_of(p).map(|(b, ..)| b.rect),
            Part::Tab(i) => self.strip_rect().and_then(|strip| self.tabs.tab_rect(strip, i)),
            Part::TabClose(i) => self.strip_rect().and_then(|strip| self.tabs.close_rect(strip, i)),
            Part::NewTab => self.strip_rect().map(|strip| self.tabs.new_rect(strip)),
            Part::FavoritesStar => self.strip_rect().map(|strip| self.tabs.star_rect(strip)),
            Part::Command(_) => None,
        }
    }

    fn enabled(&self, part: Part) -> bool {
        match part {
            Part::Tool(t) => self.tool_enabled(t),
            Part::Arrow(Tool::Back) => self.stack.can_back(),
            Part::Arrow(Tool::Forward) => self.stack.can_forward(),
            Part::AddressList => !self.typed.list().is_empty(),
            _ => true,
        }
    }

    fn focus(&self) -> Part {
        Part::Address
    }

    fn set_focus(&mut self, part: Part) {
        if part == Part::Address && !self.field.focused {
            self.field.focus();
        }
    }

    fn tab_stops(&self) -> Vec<Part> {
        vec![Part::Address]
    }

    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
        if part.is_none() {
            // Let go (or the mouse taken away): a held bar part stops.
            self.held = None;
            self.grab = None;
        }
    }

    /// A key was used: 2000 underlines the access keys from now on (98 always does).
    fn show_keys(&mut self) {
        self.bar.show_keys = true;
    }

    fn enter(&self) -> Part {
        Part::Go
    }

    fn escape(&self) -> Part {
        Part::Tool(Tool::Stop)
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        if let (Some(i), false) = (self.chosen, self.menu_open) {
            let n = menus::titles_version(self.version).len();
            match key {
                Key::Left => self.chosen = Some((i + n - 1) % n),
                Key::Right => self.chosen = Some((i + 1) % n),
                Key::Down | Key::Up | Key::Enter => return Some(self.open_menu_by_keyboard(i)),
                Key::Modifier => {}
                _ => self.show_menu(None),
            }
            return Some(Vec::new());
        }
        const VK_F5: u16 = 0x74;
        if mods.ctrl {
            // IE's own: Ctrl+H History, Ctrl+D Add to Favorites, and IE 7/8's tab keys.
            let command = match key {
                Key::Other(0x48) => Some(Command::History),
                Key::Other(0x44) if self.menu_state().can_add_favorite => Some(Command::AddFavorite),
                Key::Other(0x54) if self.version.has_tabs() => Some(Command::NewTab),
                Key::Other(0x57) if self.version.has_tabs() => Some(Command::CloseTab),
                Key::Tab if self.version.has_tabs() => {
                    if self.tabs.cycle(mods.shift) {
                        return Some(vec![Effect::Activate(Part::Tab(self.tabs.active()))]);
                    }
                    return Some(Vec::new());
                }
                _ => None,
            };
            if let Some(command) = command {
                return Some(vec![Effect::Activate(Part::Command(command))]);
            }
        }
        if key == Key::Other(VK_F5) {
            return Some(vec![Effect::Activate(Part::Tool(Tool::Refresh))]);
        }
        if self.field.focused {
            return match key {
                // Ctrl+Enter: Internet Explorer's "www." and ".com" around one bare word.
                Key::Enter if mods.ctrl => {
                    let typed = self.typed_address();
                    let whole = nav::with_www(&typed);
                    if whole != typed {
                        self.field.edit.set(&whole);
                    }
                    Some(vec![Effect::Activate(Part::Go)])
                }
                Key::Enter => Some(vec![Effect::Activate(Part::Go)]),
                Key::Escape => {
                    let place = self.field.place_text.clone();
                    self.field.show(&place);
                    Some(Vec::new())
                }
                Key::Tab => Some(Vec::new()),
                _ => self.field.edit_key(key, mods).or(Some(Vec::new())),
            };
        }
        match key {
            Key::Escape => Some(vec![Effect::Activate(Part::Tool(Tool::Stop))]),
            Key::Tab | Key::Enter => {
                self.field.focus();
                Some(vec![Effect::Activate(Part::Address)])
            }
            _ => Some(Vec::new()),
        }
    }

    /// The mouse's side buttons and the browser keys over the window's own parts (issue 50): Back
    /// and Forward as the toolbar's buttons and Alt+Left / Alt+Right; nothing while a menu of the
    /// menu bar is open or there is nowhere to go. Over the page the page itself takes them.
    fn browse(&mut self, way: crate::kit::Browse) -> Option<Vec<Effect<Part>>> {
        let tool = match way {
            crate::kit::Browse::Back => Tool::Back,
            crate::kit::Browse::Forward => Tool::Forward,
        };
        Some(if self.chosen.is_none() && self.tool_enabled(tool) { vec![Effect::Activate(Part::Tool(tool))] } else { Vec::new() })
    }

    fn alt_key_with_mods(&mut self, key: Key, _mods: Mods) -> Option<Vec<Effect<Part>>> {
        let tool = match key {
            Key::Left => Tool::Back,
            Key::Right => Tool::Forward,
            Key::Home => Tool::Home,
            _ => return None,
        };
        Some(if self.tool_enabled(tool) { vec![Effect::Activate(Part::Tool(tool))] } else { Vec::new() })
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.field.focused && !ch.is_control() {
            self.field.key(EditKey::Char(ch), false);
        }
        Vec::new()
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        let ch = ch.to_ascii_lowercase();
        // Alt+D: the address bar ("A&ddress").
        if ch == 'd' {
            self.field.focus();
            return vec![Effect::Activate(Part::Address)];
        }
        let found = menus::titles_version(self.version).iter().position(|t| {
            let mut it = t.chars();
            while let Some(c) = it.next() {
                if c == '&' {
                    return it.next().is_some_and(|k| k.to_ascii_lowercase() == ch);
                }
            }
            false
        });
        match found {
            Some(i) => self.open_menu_by_keyboard(i),
            None => Vec::new(),
        }
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        Vec::new()
    }

    fn press(&mut self, part: Option<Part>, x: i32, y: i32) -> Press<Part> {
        if part != Some(Part::Address) && self.field.focused {
            self.field.blur();
        }
        match part {
            Some(p @ (Part::Minimize | Part::Maximize | Part::Close)) => Press::Hold(p),
            Some(p @ (Part::Icon | Part::Menu(_))) => Press::Act(p),
            Some(p @ (Part::Tab(_) | Part::TabClose(_) | Part::NewTab | Part::FavoritesStar)) => Press::Act(p),
            Some(p @ (Part::Arrow(_) | Part::AddressList)) => Press::Act(p),
            Some(Part::Tool(t)) if self.tool_enabled(t) => Press::Hold(Part::Tool(t)),
            Some(Part::Go) => Press::Hold(Part::Go),
            Some(Part::Bar(p @ (ScrollPart::ThumbV | ScrollPart::ThumbH))) => {
                let s = self.scroll.unwrap_or_default();
                let (along, pos) = if p.vertical() { (y, s.y) } else { (x, s.x) };
                self.grab = Some((p, along, pos));
                Press::Grab(Part::Bar(p), 0)
            }
            Some(Part::Bar(p)) => {
                // Scrolls at once, again after a moment while held (`tick`).
                self.scroll_step(p);
                self.held = Some(Held { part: p, at: (x, y), ticks: 0 });
                Press::Grab(Part::Bar(p), 0)
            }
            Some(Part::Address) => {
                // Windows' edit box in the address bar, as the folder windows have it (brief
                // 125): the first click from elsewhere selects the whole address (98's
                // `address-clicked`); with the keyboard a click puts the caret at the letter
                // clicked (Shift: the selection grows), held a drag selects.
                // The first one is carried out too: the window takes the keyboard from the page.
                let font = self.font.clone();
                match font {
                    Some(font) if self.field.focused => {
                        let (tx, _) = self.chrome.address_text_at();
                        self.field.press_at(&font, x - tx, self.shift_press);
                        Press::Grab(Part::Address, 0)
                    }
                    _ => {
                        self.field.focus();
                        Press::Act(Part::Address)
                    }
                }
            }
            Some(_) => Press::Done,
            None => Press::Nothing,
        }
    }

    /// The thumb dragged: the page follows (along the bar from where it was grabbed); a held arrow
    /// or track notes where the pointer is.
    fn drag(&mut self, part: Part, _grab_y: i32, _value: i32, x: i32, y: i32) -> bool {
        if part == Part::Address {
            // Dragging over the address selects (brief 125, as the folder windows).
            let Some(font) = self.font.clone() else { return false };
            let (tx, _) = self.chrome.address_text_at();
            return self.field.drag_at(&font, x - tx);
        }
        if let Some((p, along, start)) = self.grab {
            let Some((bar, _, page, total)) = self.bar_of(p) else { return false };
            let now = if p.vertical() { y } else { x };
            let to = bar.dragged(start, now - along, page, total);
            let s = self.scroll.unwrap_or_default();
            if p.vertical() { self.scroll_to(s.x, to) } else { self.scroll_to(to, s.y) }
            return true;
        }
        if let Some(h) = &mut self.held {
            h.at = (x, y);
        }
        false
    }

    fn dropped(&mut self, _part: Part, _x: i32, _y: i32) -> Vec<Effect<Part>> {
        self.held = None;
        self.grab = None;
        Vec::new()
    }

    /// The wheel over the window's own parts (over the page, the engine has it): the page scrolls.
    fn wheel(&mut self, notches: i32) {
        if let Some(s) = self.scroll.filter(|_| self.classic) {
            self.scroll_to(s.x, s.y - scroll::WHEEL * i64::from(notches));
        }
    }

    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        // In the address bar with the keyboard: a word selected (an address without spaces is one
        // word), as the folder windows (brief 125).
        if self.hit(x, y) == Some(Part::Address) && self.field.focused {
            let font = self.font.clone()?;
            let (tx, _) = self.chrome.address_text_at();
            self.field.double_click_at(&font, x - tx);
            return Some(Vec::new());
        }
        // A double click on the title bar maximizes or restores.
        (self.hit(x, y).is_none() && self.title_rows(y)).then(|| vec![Effect::Activate(Part::Maximize)])
    }

    fn hover(&mut self, x: i32, y: i32) -> bool {
        let before = (self.bar.hot_title, self.bar.hot_tool, self.bar.hot_go, self.hot_tab);
        self.hot_tab = match self.hit(x, y) {
            Some(Part::Tab(i) | Part::TabClose(i)) => Some(i),
            _ => None,
        };
        let part = self.hit(x, y);
        self.bar.hot_title = match part {
            Some(Part::Menu(i)) => Some(i),
            _ => None,
        };
        self.bar.hot_tool = match part {
            Some(Part::Tool(t)) if self.tool_enabled(t) => Some((t, false)),
            Some(Part::Arrow(t)) if self.tool_enabled(t) => Some((t, true)),
            _ => None,
        };
        self.bar.hot_go = part == Some(Part::Go);
        before != (self.bar.hot_title, self.bar.hot_tool, self.bar.hot_go, self.hot_tab)
    }

    fn pointer_left(&mut self) -> bool {
        let changed = self.bar.hot_title.is_some() || self.bar.hot_tool.is_some() || self.bar.hot_go || self.hot_tab.is_some();
        self.hot_tab = None;
        self.bar.hot_title = None;
        self.bar.hot_tool = None;
        self.bar.hot_go = false;
        changed
    }

    fn pointer(&self, x: i32, y: i32) -> Pointer {
        if self.chrome.combo_inside().contains(x, y) && !self.chrome.combo_button.contains(x, y) { Pointer::Text } else { Pointer::Arrow }
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    fn menu_key(&mut self) -> Vec<Effect<Part>> {
        if self.chosen.is_some() {
            self.show_menu(None);
        } else {
            self.chosen = Some(0);
            self.bar.show_keys = true;
        }
        Vec::new()
    }

    fn has_caret(&self) -> bool {
        self.field.focused && self.active
    }

    fn blink(&mut self, on: bool) {
        self.field.caret_on = on;
    }

    fn paste(&mut self, text: &str) {
        if self.field.focused {
            self.field.paste(text);
        }
    }

    fn take_copy(&mut self) -> Option<String> {
        self.field.copied.take()
    }

    fn mouse_mods(&mut self, mods: Mods) {
        self.shift_press = mods.shift;
    }

    /// The right button on the address bar (brief 125, as the folder windows): pressed, the field
    /// takes the keyboard (everything selected when it had not); let go, the field's menu (Undo,
    /// Cut, Copy, Paste, Delete, Select All) opens.
    fn button(&mut self, button: Button, down: bool, x: i32, y: i32) -> Vec<Effect<Part>> {
        if button != Button::Right || self.hit(x, y) != Some(Part::Address) {
            return Vec::new();
        }
        if down {
            if !self.field.focused {
                self.field.focus();
                // The window takes the keyboard from the page, as a left click does.
                return vec![Effect::Activate(Part::Address)];
            }
            return Vec::new();
        }
        if self.field.focused { vec![Effect::FieldMenu] } else { Vec::new() }
    }

    fn field_menu(&self, clipboard_has_text: bool) -> Option<crate::paint::Menu> {
        self.field.focused.then(|| self.field.menu(clipboard_has_text))
    }

    fn field_menu_at(&self) -> Option<(i32, i32)> {
        crate::edit::middle(self.rect(Part::Address)?)
    }

    fn field_menu_chosen(&mut self, index: usize) -> Vec<Effect<Part>> {
        if self.field.focused { self.field.menu_chosen(index) } else { Vec::new() }
    }

    /// The page took the keyboard (a click in it): the address bar lets go of it, so the next
    /// click there selects the whole address again (IE's own address bar).
    fn keyboard_to_child(&mut self) {
        if self.field.focused {
            self.field.blur();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fonts() -> (Font, Font) {
        let r = Font::parse(include_str!("../../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        let b = Font::parse(include_str!("../../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap();
        (r, b)
    }

    fn window(era: Era, size: (i32, i32)) -> BrowserWindow {
        let (r, b) = fonts();
        let mut w = BrowserWindow::new(era, size);
        w.layout(&Fonts { regular: &r, bold: &b });
        w
    }

    #[test]
    fn the_frame_stands_where_internet_explorer_4_put_it() {
        // `win98-truecolor-ie-page-local`: a window 600x411.
        let w = window(Era::Win98, (600, 411));
        let ch = &w.chrome;
        assert_eq!((ch.menu_band.y, ch.tool_band.y, ch.address_band.y), (25, 49, 91));
        let b: Vec<_> = ch.buttons.iter().map(|b| (b.tool, b.main.x, b.main.w, b.arrow.map(|a| a.w))).collect();
        assert_eq!(
            b,
            vec![
                (Tool::Back, 15, 54, Some(14)),
                (Tool::Forward, 83, 54, Some(14)),
                (Tool::Stop, 151, 55, None),
                (Tool::Refresh, 206, 55, None),
                (Tool::Home, 261, 55, None),
            ]
        );
        assert_eq!(ch.combo.right(), 550, "the Links band after it");
        assert_eq!(ch.links.map(|l| l.x), Some(554));
        assert_eq!(w.page(), Rect::new(4, 118, 592, 269), "from the rebar to 20 above the frame");
        let parts: Vec<_> = w.status_parts().iter().map(|p| (p.x, p.w)).collect();
        assert_eq!(parts, vec![(4, 78), (84, 148), (234, 22), (258, 22), (282, 22), (306, 290)]);
        assert_eq!(w.status_parts()[0].y, 389);
    }

    #[test]
    fn the_frame_stands_where_internet_explorer_5_put_it() {
        // `win2000-truecolor-ie-page-local`, 600x411 (measured with MS Sans Serif here: the
        // buttons' places do not depend on the letters but Back's).
        let w = window(Era::Win2000, (600, 411));
        let ch = &w.chrome;
        let forward = ch.buttons[1];
        assert_eq!((forward.main.w, forward.arrow.map(|a| a.w)), (24, Some(13)));
        assert_eq!(ch.buttons[2].main.x, forward.arrow.unwrap().right(), "Stop right after Forward's arrow");
        assert_eq!(ch.buttons.iter().skip(2).map(|b| b.main.w).collect::<Vec<_>>(), vec![24, 24, 24]);
        let go = ch.go.unwrap();
        assert_eq!((ch.combo.right() + 2, go.w), (go.x, 43));
        assert_eq!((ch.combo.right(), go.x), (495, 497));
        assert_eq!(ch.links.map(|l| (l.x, l.right())), Some((544, 594)));
        let parts: Vec<_> = w.status_parts().iter().map(|p| (p.x, p.w)).collect();
        assert_eq!(parts, vec![(4, 391), (397, 22), (421, 22), (445, 151)]);
    }

    #[test]
    fn the_buttons_follow_the_page() {
        let mut w = window(Era::Win98, (600, 410));
        assert!(!w.enabled(Part::Tool(Tool::Back)) && !w.enabled(Part::Tool(Tool::Forward)));
        assert!(w.enabled(Part::Tool(Tool::Stop)) && w.enabled(Part::Tool(Tool::Home)));
        w.with_nav(|n| {
            n.starting("https://web.archive.org/");
            n.source_changed("https://web.archive.org/");
            n.history_changed(true, false);
        });
        assert!(w.enabled(Part::Tool(Tool::Back)));
        assert_eq!(w.field.text, "https://web.archive.org/");
        assert_eq!(w.title(), "https://web.archive.org/ - Microsoft Internet Explorer");
        assert_eq!(w.press(Some(Part::Tool(Tool::Forward)), 0, 0), Press::Done, "grayed Forward does nothing");
        // The logo turns while loading and rests after.
        assert!(w.tick());
        assert_eq!(w.logo_frame(), 1);
        w.with_nav(|n| {
            n.title_changed("Wayback Machine");
            n.completed();
        });
        assert_eq!(w.logo_frame(), 0);
        assert!(!w.tick());
        assert_eq!(w.title(), "Wayback Machine - Microsoft Internet Explorer");
    }

    #[test]
    fn a_typed_address_stays_until_the_page_changes() {
        let mut w = window(Era::Win2000, (600, 410));
        w.with_nav(|n| n.source_changed("https://a.example/"));
        w.press(Some(Part::Address), 0, 0);
        assert!(w.field.all_selected(), "the first click selects the whole address");
        for ch in "b.example".chars() {
            w.typed(ch);
        }
        w.with_nav(|n| n.title_changed("A"));
        assert_eq!(w.typed_address(), "b.example", "a title arriving leaves what was typed");
        assert_eq!(w.key(Key::Enter, Mods::default()), Some(vec![Effect::Activate(Part::Go)]));
        assert_eq!(w.key(Key::Escape, Mods::default()), Some(vec![]));
        assert_eq!(w.typed_address(), "https://a.example/", "Esc gives the page's address back");
        // Typed and sent: the next page's address shows (the live try of 2026-11-27: Back to the
        // start page left the typed address standing).
        w.press(Some(Part::Address), 0, 0);
        w.typed('x');
        w.address_sent();
        w.with_nav(|n| n.source_changed("https://c.example/"));
        assert_eq!(w.typed_address(), "https://c.example/");
    }

    #[test]
    fn the_address_box_is_windows_edit_box() {
        // Brief 125 (the owner: "another click does nothing, like it doesn't unhighlight"): whole
        // clicks through the kit's controller, as the window gets them.
        use crate::kit::{Button, Controller};
        for era in [Era::Win98, Era::Win2000] {
            let mut w = window(era, (600, 410));
            let mut c: Controller<Part> = Controller::default();
            w.with_nav(|n| n.source_changed("https://a.example/page"));
            let combo = w.chrome.combo;
            let (tx, ty) = w.chrome.address_text_at();
            let y = combo.y + combo.h / 2;
            let font = w.font.clone().unwrap();
            let at = |k: usize| tx + font.measure(&"https://a.example/page"[..k]);
            let click = |w: &mut BrowserWindow, c: &mut Controller<Part>, x: i32| {
                let mut effects = c.mouse_down(w, x, y);
                effects.extend(c.mouse_up(w, x, y));
                effects
            };
            // The first click from elsewhere selects everything, and the window takes the keyboard.
            assert_eq!(click(&mut w, &mut c, at(5)), vec![Effect::Activate(Part::Address)], "{era:?}");
            assert!(w.field.focused && w.field.all_selected(), "{era:?}");
            // The second click puts the caret at the letter clicked, nothing selected.
            assert_eq!(click(&mut w, &mut c, at(8) + 1), vec![Effect::Capture, Effect::Release], "{era:?}: held for a drag, nothing else");
            assert_eq!((w.field.caret, w.field.selection()), (8, (8, 8)), "{era:?}");
            // A drag selects.
            c.mouse_down(&mut w, at(8), y);
            c.mouse_move(&mut w, at(12), y);
            c.mouse_up(&mut w, at(12), y);
            assert_eq!(w.field.selection(), (8, 12), "{era:?}");
            // Shift+click grows it.
            w.mouse_mods(Mods { shift: true, ctrl: false });
            click(&mut w, &mut c, at(17));
            w.mouse_mods(Mods::default());
            assert_eq!(w.field.selection(), (8, 17), "{era:?}");
            // A double click selects a word (the address has no spaces: all of it).
            click(&mut w, &mut c, at(3));
            assert_eq!(w.double_click(at(3), y), Some(vec![]), "{era:?}");
            assert!(w.field.all_selected(), "{era:?}");
            // The keys: Home, Shift+End, Ctrl+A, typing, Esc gives the address back, Enter goes.
            w.key(Key::Home, Mods::default());
            assert_eq!(w.field.caret, 0);
            w.key(Key::End, Mods { shift: true, ctrl: false });
            assert!(w.field.all_selected());
            w.key(Key::End, Mods::default());
            w.key(Key::Left, Mods { shift: true, ctrl: false });
            assert_eq!(w.field.selection(), (21, 22));
            w.key(Key::Other(0x41), Mods { shift: false, ctrl: true });
            assert!(w.field.all_selected(), "Ctrl+A");
            w.typed('x');
            assert_eq!(w.typed_address(), "x");
            assert_eq!(w.key(Key::Escape, Mods::default()), Some(vec![]));
            assert_eq!(w.typed_address(), "https://a.example/page", "Esc gives the address back");
            assert!(w.field.all_selected());
            assert_eq!(w.key(Key::Enter, Mods::default()), Some(vec![Effect::Activate(Part::Go)]));
            // Ctrl+Enter: one bare word becomes www.<word>.com, then goes.
            w.key(Key::Other(0x41), Mods { shift: false, ctrl: true });
            for ch in "youtube".chars() {
                w.typed(ch);
            }
            assert_eq!(w.key(Key::Enter, Mods { shift: false, ctrl: true }), Some(vec![Effect::Activate(Part::Go)]));
            assert_eq!(w.typed_address(), "www.youtube.com", "{era:?}");
            w.key(Key::Escape, Mods::default());
            // The right button: the field's own menu, Undo grey (nothing to undo), Select All grey
            // (everything selected), Paste as the clipboard says.
            assert!(!c.button(&mut w, Button::Right, true, at(4), y).contains(&Effect::FieldMenu));
            assert!(c.button(&mut w, Button::Right, false, at(4), y).contains(&Effect::FieldMenu));
            let menu = w.field_menu(true).unwrap();
            let labels: Vec<(String, bool)> = menu.entries.iter().filter(|e| e.kind != crate::paint::EntryKind::Separator).map(|e| (e.label.replace('&', ""), e.disabled)).collect();
            assert_eq!(labels.iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["Undo", "Cut", "Copy", "Paste", "Delete", "Select All"]);
            assert!(labels[0].1 && !labels[2].1 && !labels[3].1 && labels[5].1);
            // Copy from the menu leaves the text for the clipboard.
            assert_eq!(w.field_menu_chosen(3), vec![Effect::Copy]);
            assert_eq!(w.take_copy().as_deref(), Some("https://a.example/page"));
            assert!(w.field_menu_at().is_some_and(|(x, yy)| combo.contains(x, yy)));
            // The page takes the keyboard: the field lets go of it; the next click selects all again.
            w.keyboard_to_child();
            assert!(!w.field.focused && !w.has_caret());
            assert_eq!(click(&mut w, &mut c, at(8)), vec![Effect::Activate(Part::Address)]);
            assert!(w.field.all_selected(), "{era:?}: back from the page, everything selected");
            assert!(ty >= combo.y);
        }
    }

    #[test]
    fn the_classic_bars_stand_where_internet_explorer_had_them_and_scroll_the_page() {
        let mut w = window(Era::Win2000, (600, 411));
        // The page's pane 4..596 x 100..387; inside its edge 6..594 x 102..385.
        let (v, h) = w.bars();
        assert_eq!(v.map(|b| b.rect), Some(Rect::new(578, 102, 16, 283)), "the vertical bar always, idle at first");
        assert!(h.is_none());
        assert_eq!(w.view_rect(), Rect::new(6, 102, 572, 283));
        assert_eq!(w.take_scroll_request(), None);
        // A page three views high and wider than the view: the horizontal bar comes.
        w.set_scroll(PageScroll::parse("bevel95-scroll 0 0 572 267 900 801"));
        let (v, h) = w.bars();
        assert_eq!(h.map(|b| b.rect), Some(Rect::new(6, 369, 572, 16)));
        assert_eq!(v.map(|b| b.rect.h), Some(267));
        assert_eq!(w.view_rect(), Rect::new(6, 102, 572, 267));
        // The down arrow: one line at once, again once held long enough.
        let down = Rect::new(578, 102 + 267 - 16, 16, 16);
        assert_eq!(w.hit(down.x + 3, down.y + 3), Some(Part::Bar(ScrollPart::Down)));
        assert!(matches!(w.press(Some(Part::Bar(ScrollPart::Down)), down.x + 3, down.y + 3), Press::Grab(..)));
        assert_eq!(w.take_scroll_request(), Some((0, scroll::LINE)));
        for _ in 0..scroll::REPEAT_AFTER - 1 {
            w.tick();
        }
        assert_eq!(w.take_scroll_request(), None, "not yet repeating");
        w.tick();
        assert_eq!(w.take_scroll_request(), Some((0, 2 * scroll::LINE)));
        w.dropped(Part::Bar(ScrollPart::Down), 0, 0);
        // The thumb dragged to the bottom: the page's end.
        let t = v.unwrap().thumb(80, 267, 801).unwrap();
        w.press(Some(Part::Bar(ScrollPart::ThumbV)), t.x + 4, t.y + 4);
        w.drag(Part::Bar(ScrollPart::ThumbV), 0, 0, t.x + 4, t.y + 4 + 1000);
        assert_eq!(w.take_scroll_request(), Some((0, 801 - 267)));
        w.set_pressed(None);
        // The wheel: 100 a notch, up from the end.
        w.wheel(1);
        assert_eq!(w.take_scroll_request(), Some((0, 801 - 267 - scroll::WHEEL)));
        // Classic Scroll Bars off: no bars, the engine's own, the whole pane for the view.
        w.toggle_classic();
        assert_eq!(w.bars(), (None, None));
        assert_eq!(w.view_rect(), Rect::new(6, 102, 588, 283));
    }

    #[test]
    fn a_page_that_fits_leaves_the_bar_idle() {
        let mut w = window(Era::Win98, (600, 411));
        w.set_scroll(PageScroll::parse("bevel95-scroll 0 0 572 265 572 265"));
        let (v, _) = w.bars();
        let v = v.unwrap();
        assert_eq!(v.thumb(0, 265, 265), None);
        w.press(Some(Part::Bar(ScrollPart::PageDown)), v.rect.x + 3, v.rect.y + 100);
        assert_eq!(w.take_scroll_request(), None, "nothing to scroll");
    }

    #[test]
    fn alt_keys_go_back_and_forward() {
        let mut w = window(Era::Win98, (600, 410));
        assert_eq!(w.alt_key_with_mods(Key::Left, Mods::default()), Some(vec![]), "nowhere to go");
        w.with_nav(|n| n.history_changed(true, true));
        assert_eq!(w.alt_key_with_mods(Key::Left, Mods::default()), Some(vec![Effect::Activate(Part::Tool(Tool::Back))]));
        assert_eq!(w.alt_key_with_mods(Key::Right, Mods::default()), Some(vec![Effect::Activate(Part::Tool(Tool::Forward))]));
        assert_eq!(w.access('g'), vec![Effect::Activate(Part::Menu(3))], "98's Go");
        assert_eq!(w.access('d'), vec![Effect::Activate(Part::Address)]);
    }

    /// The side buttons (issue 50) do what Alt+Left and Alt+Right do; taken even when nowhere to go.
    #[test]
    fn side_buttons_go_back_and_forward() {
        use crate::kit::Browse;
        let mut w = window(Era::Win2000, (600, 410));
        assert_eq!(w.browse(Browse::Back), Some(vec![]), "nowhere to go");
        w.with_nav(|n| n.history_changed(true, false));
        assert_eq!(w.browse(Browse::Back), Some(vec![Effect::Activate(Part::Tool(Tool::Back))]));
        assert_eq!(w.browse(Browse::Forward), Some(vec![]));
        w.chosen = Some(0);
        assert_eq!(w.browse(Browse::Back), Some(vec![]), "a menu is open");
    }

    #[test]
    fn xp_wears_ie6_and_vista_and_7_wear_tabs() {
        let mut w = window(Era::Win2000, (600, 411));
        w.set_look(Era::Win2000, BarStyle::Xp);
        assert_eq!(w.version, IeVersion::Ie6);
        assert!(w.strip_rect().is_none(), "IE 6 has no tabs");
        assert_eq!(w.command_at(3, 1), Some(Command::OrganizeFavorites));
        w.set_look(Era::Win2000, BarStyle::Vista);
        assert_eq!(w.version, IeVersion::Ie7);
        let strip = w.strip_rect().unwrap();
        assert_eq!(w.page().y, strip.bottom(), "the page begins under the strip");
        assert_eq!(w.command_at(0, 0), Some(Command::NewTab));
        assert_eq!(w.open_tab(), Some(1));
        assert_eq!(w.tabs.len(), 2);
        let tab = w.rect(Part::Tab(0)).unwrap();
        assert_eq!(w.hit(tab.x + 8, tab.y + 5), Some(Part::Tab(0)));
        // Ctrl+W closes the front tab through the command part.
        assert_eq!(
            w.key(Key::Other(0x57), Mods { shift: false, ctrl: true }),
            Some(vec![Effect::Activate(Part::Command(Command::CloseTab))])
        );
        assert_eq!(w.close_tab(1), tabs::Close::Closed);
        w.set_look(Era::Win2000, BarStyle::Seven);
        assert_eq!(w.version, IeVersion::Ie8);
        // Back's list follows the pages visited.
        w.with_nav(|n| n.source_changed("https://a.example/"));
        w.with_nav(|n| n.source_changed("https://b.example/"));
        assert!(w.enabled(Part::Arrow(Tool::Back)));
        assert_eq!(w.stack.back_list().len(), 1);
    }
}
