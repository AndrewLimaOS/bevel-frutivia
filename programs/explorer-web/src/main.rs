//! Internet Explorer for Bevel95, a first pass: IE 4.01 in the Windows 98 look and IE 5.01 in the
//! Windows 2000 look (the 98 one under 95 for now). The window, its frame, menus, toolbar, address
//! bar, logo and status bar are Bevel95's own (`bevel_core::web`); the page inside is Windows' own
//! web engine, WebView2, laid over the window's page pane (`webview`).
//!
//! It is the one part of Bevel95 that goes on the internet. Its start page is its own (`start.htm`,
//! shipped inside the program; a `start.htm` beside the program, if there is one, is shown
//! instead), shown without asking anyone for anything; but the engine talks to Microsoft by itself
//! once it has started (measured: build-notes.md, round 3), and SmartScreen checks each address
//! visited. The engine keeps its data (history, cookies, cache, site permissions, crash dumps) in
//! Bevel95's data folder, in a folder of its own (`webview::DATA_FOLDER`). Bevel95 itself keeps
//! two files of its own there: `favorites.txt` (the Favorites menu and the Links band's pages,
//! `bevel_core::web::favorites`) and `history.txt` (a line for each page that finishes loading,
//! `bevel_core::web::history`: kept in that file only, sent nowhere, and the log never sees an
//! address or a title). Windows a
//! page opens by itself are refused; links that would start other programs too; downloads and
//! permission questions are the engine's own.
#![windows_subsystem = "windows"]

mod webview;

use std::cell::RefCell;
use std::ptr::null_mut;
use std::rc::Rc;

use bevel_core::folder::explorer::Tool;
use bevel_core::kit::Form;
use bevel_core::scale::Scale;
use bevel_core::theme::{Era, Theme};
use bevel_core::web::context::{self, Action};
use bevel_core::web::favorites::Favorites;
use bevel_core::web::history::History;
use bevel_core::web::menus::{self, Command};
use bevel_core::web::error;
use bevel_core::web::nav::{Open, to_open};
use bevel_core::web::remembered::{self, Remembered};
use bevel_core::web::scroll::{self, PageScroll};
use bevel_core::web::history_window::{self, HistoryWindow};
use bevel_core::web::organize::{self, OrganizeWindow};
use bevel_core::web::tabs::Close as TabClose;
use bevel_core::web::{BrowserWindow, Part};
use bevel_winkit::state_file;
use bevel_winkit::kit::{self, Hosted, Kind, Look};
use bevel_winkit::log::{data_dir, log};
use bevel_winkit::look;
use bevel_winkit::menu;
use bevel_winkit::util::wide;
use bevel_core::web::nav::{Refused, page_link_allowed};
use webview::{EnvResult, Event, MenuRequest, NewWindowRequest, Page, Shared};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, DispatchMessageW, GWL_STYLE, GetMessageW, GetWindowLongW, GetWindowRect, MSG, SW_MINIMIZE,
    SetWindowLongW, ShowWindow, TranslateMessage, WS_CLIPCHILDREN, WS_EX_NOACTIVATE, WS_OVERLAPPEDWINDOW,
};

/// The logo's timer: about 47 ms a frame (IE 5's, measured on the 2000 Reference PC).
const LOGO: usize = 2;
const LOGO_MS: u32 = 47;
/// The window's size when it opens (1x pixels): the Reference PCs' Internet Explorer windows.
const OPEN_SIZE: (i32, i32) = (600, 411);
/// What the page's pane says when no web engine shows the page, and why (one more sentence).
const NOT_CONNECTED: &str = "The page view is not connected yet.";
const NOT_FOUND: &str = "Windows' web engine (WebView2) was not found on this computer.";
const UNKNOWN_VERSION: &str = "The web engine installed on this computer is a version Bevel95 does not know yet.";
const ENGINE_STOPPED: &str = "Windows' web engine stopped. Close this window and open it again.";

fn not_connected(failure: webview::EnvFailure) -> String {
    let why = match failure {
        webview::EnvFailure::NotFound => NOT_FOUND,
        webview::EnvFailure::UnknownVersion => UNKNOWN_VERSION,
    };
    format!("{NOT_CONNECTED}\n{why}")
}

/// The start page shipped inside the program (the owner's to edit: `programs/explorer-web/start.htm`).
const START_PAGE: &str = include_str!("../start.htm");

/// One browser window.
struct Browser {
    form: BrowserWindow,
    page: Shared,
    scale: Scale,
    /// The look's colors (the inner scroll bars' style is made from them).
    theme: &'static Theme,
    hwnd: HWND,
    /// The page's request for this window (it opened from a link the person chose to open in a
    /// new window): handed to the engine once the view is there (`None`: the start page).
    first: Option<NewWindowRequest>,
    /// The window was opened from a page (it closes without asking when its page asks).
    opened_by_page: bool,
    /// The address whose failure was last said (`error::said_already`), until a page loads.
    failed_at: Option<String>,
    /// The latest navigation the engine started: its id, its address (the last of its redirects)
    /// and whether the person started it (the review of 2026-12-08, B1).
    navigation: Option<(u64, String, bool)>,
    /// The person asked for a page since the last failure was said (Enter, Go, Refresh, Back,
    /// Forward, a link opened from the menu): a failure then may be said again (B4).
    asked: bool,
}

/// The web engine's environment: one for all of the program's windows.
enum Env {
    /// Being made: the windows waiting for it.
    Starting(Vec<(HWND, Shared)>),
    Ready(*mut std::ffi::c_void),
    Failed(webview::EnvFailure),
}

/// What is done between messages, never inside one of a window's: windows opened or closed.
enum Later {
    EnvDone(EnvResult),
    Open(Option<NewWindowRequest>),
    Close(HWND),
    /// A page asked to close a window the person opened: IE's question first.
    AskClose(HWND),
    /// A right-click in a window's page: Bevel95's own menu for it.
    Menu(HWND, MenuRequest),
    /// A page could not be reached under 98's Internet Explorer: its message box (the text).
    CannotOpen(HWND, String),
}

thread_local! {
    static ENV: RefCell<Env> = const { RefCell::new(Env::Starting(Vec::new())) };
    static LATER: RefCell<Vec<Later>> = const { RefCell::new(Vec::new()) };
    /// What the browser remembers between runs (brief 124: "state persists"), as last read or saved.
    static REMEMBERED: std::cell::Cell<Remembered> = std::cell::Cell::new(Remembered::default());
    /// The favorites, one list for every window (each window's form holds a copy to show).
    static FAVORITES: RefCell<Favorites> = RefCell::new(Favorites { items: Vec::new(), folders: Vec::new() });
    /// The history of visits, as last read or saved.
    static HISTORY: RefCell<History> = RefCell::new(History::default());
}

/// The browser's own state file, next to Bevel95's settings.txt.
fn state_path() -> std::path::PathBuf {
    data_dir().join("explorer-web.txt")
}

/// Reads what the browser remembers (a file that cannot be read: the defaults, and its saves are
/// skipped by `state_file`).
fn load_remembered() {
    let r = Remembered::parse(&state_file::load(&state_path()).text().unwrap_or_default());
    REMEMBERED.with(|c| c.set(r));
}

/// The favorites file and the history file, next to Bevel95's settings.txt.
fn favorites_path() -> std::path::PathBuf {
    data_dir().join("favorites.txt")
}

fn history_path() -> std::path::PathBuf {
    data_dir().join("history.txt")
}

/// Reads the favorites. No file at all: a first run's defaults. A file that is there is the
/// person's own, empty included (none put back); one that cannot be read runs on the defaults
/// and its saves are skipped by `state_file`, so it is kept as it is.
fn load_favorites() {
    let favorites = match state_file::load(&favorites_path()) {
        state_file::Read::Text(text) => Favorites::parse(&text),
        state_file::Read::Missing | state_file::Read::Unreadable(_) => Favorites::defaults(),
    };
    FAVORITES.with(|f| *f.borrow_mut() = favorites);
}

/// Reads the history (no file, or one that cannot be read: none kept yet, and an unreadable
/// one's saves are skipped by `state_file`).
fn load_history() {
    let history = History::parse(&state_file::load(&history_path()).text().unwrap_or_default());
    HISTORY.with(|h| *h.borrow_mut() = history);
}

/// Writes the favorites whole, through `state_file`. The log hears of a failure only, never
/// an address or a title.
fn save_favorites() {
    let text = FAVORITES.with(|f| f.borrow().to_text());
    let path = favorites_path();
    if let Err(e) = state_file::save(&path, &text)
        && !state_file::is_read_only(&e)
    {
        log(&format!("explorer-web: could not save {}: {e}", bevel_winkit::log::path_kind(&path)));
    }
}

/// Writes the history whole, through `state_file` (a line a visit, capped: small enough to
/// write on every visit). The log hears of a failure only, never an address or a title.
fn save_history() {
    let text = HISTORY.with(|h| h.borrow().to_text());
    let path = history_path();
    if let Err(e) = state_file::save(&path, &text)
        && !state_file::is_read_only(&e)
    {
        log(&format!("explorer-web: could not save {}: {e}", bevel_winkit::log::path_kind(&path)));
    }
}

/// Now, as the history counts it: seconds since 1970-01-01 (UTC). A clock before that reads
/// as 0, which the history refuses, so nothing is kept rather than a moment that cannot be.
fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Writes `r` (whole, through `state_file`) if it differs from what was last read or saved.
fn save_remembered(r: Remembered) {
    if REMEMBERED.with(|c| c.replace(r)) == r {
        return;
    }
    let path = state_path();
    if let Err(e) = state_file::save(&path, &r.to_text())
        && !state_file::is_read_only(&e)
    {
        log(&format!("explorer-web: could not save {}: {e}", bevel_winkit::log::path_kind(&path)));
    }
}

/// Whether a window whose top-left corner is at (x, y) would show on one of the screens (its title
/// bar reachable).
fn on_a_screen(x: i32, y: i32) -> bool {
    use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromPoint};
    // SAFETY: a plain query.
    !unsafe { MonitorFromPoint(windows_sys::Win32::Foundation::POINT { x: x + 40, y: y + 8 }, MONITOR_DEFAULTTONULL) }.is_null()
}

fn later(l: Later) {
    LATER.with(|q| q.borrow_mut().push(l));
}

/// The start page: `start.htm` beside the program if there is one (at most 1 MB), else the one
/// inside it.
fn start_page() -> String {
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("start.htm")));
    if let Some(path) = beside
        && std::fs::metadata(&path).is_ok_and(|m| m.len() <= 1 << 20)
        && let Ok(text) = std::fs::read_to_string(&path)
    {
        return text;
    }
    START_PAGE.to_string()
}

/// The look the bar is set to, as the browser shows it (98's under 95).
fn browser_look() -> (Era, Look) {
    let (era, paints) = look::load();
    let shown = BrowserWindow::era_for(era);
    if shown == era { (era, paints) } else { (shown, look::for_look(shown, look::colors(), paints.scale)) }
}

/// The bar style as the browser's version reads it (IE 6 under XP, IE 7/8 under Vista/7).
fn browser_style() -> bevel_core::theme::BarStyle {
    look::bar_style()
}

impl Browser {
    /// Remembers this window's place and size (its restored ones when maximized or minimized:
    /// Windows' placement) and View's two switches (brief 124).
    fn remember(&self) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowPlacement, SW_SHOWMAXIMIZED, WINDOWPLACEMENT};
        let mut r = REMEMBERED.with(std::cell::Cell::get);
        r.status_bar = self.form.status_bar;
        r.classic = self.form.classic;
        if !self.hwnd.is_null() {
            let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            // SAFETY: our own window and a correctly sized struct.
            if unsafe { GetWindowPlacement(self.hwnd, &mut wp) } != 0 {
                // As with the classic frame (XP's is taller: XP folder windows).
                let n = bevel_winkit::kit::classic_rect(self.hwnd, wp.rcNormalPosition);
                let s = self.scale;
                let (w, h) = (s.old(n.right - n.left), s.old(n.bottom - n.top));
                r.place = Some((n.left, n.top));
                r.size = Some((w.clamp(remembered::LEAST.0, remembered::MOST.0), h.clamp(remembered::LEAST.1, remembered::MOST.1)));
                r.maximized = wp.showCmd == SW_SHOWMAXIMIZED as u32;
            }
        }
        save_remembered(r);
    }

    /// The page view's place: the pane inside its sunken edge, in the window's pixels.
    fn place_page(&self) {
        let r = self.form.view_rect();
        let s = self.scale;
        webview::place(&self.page, RECT { left: s.at(r.x), top: s.at(r.y), right: s.at(r.right()), bottom: s.at(r.bottom()) });
    }

    fn go_home(&mut self) {
        self.form.with_nav(|n| n.going_home());
        webview::navigate_to_string(&self.page, &start_page());
    }

    /// The script added to every document (the classic scroll bars), on or off as View > Classic
    /// Scroll Bars says; the page shown follows at once.
    fn classic_script(&self) {
        if self.form.classic {
            let script = scroll::page_script(self.theme);
            webview::add_script(&self.page, &script);
            webview::execute_script(&self.page, scroll::OFF_SCRIPT);
            webview::execute_script(&self.page, &script);
        } else {
            webview::remove_script(&self.page);
            webview::execute_script(&self.page, scroll::OFF_SCRIPT);
        }
    }

    /// Bevel95's scroll bar was used: the engine scrolls the page there.
    fn send_scroll(&mut self) {
        if let Some((x, y)) = self.form.take_scroll_request() {
            webview::execute_script(&self.page, &scroll::scroll_to_script(x, y));
        }
    }

    /// The page's scrolling as reported (the view's place follows when the across bar comes or goes).
    fn show_scroll(&mut self, s: Option<PageScroll>) {
        let before = self.form.view_rect();
        self.form.set_scroll(s);
        if self.form.view_rect() != before {
            self.place_page();
        }
    }

    fn go(&mut self, to: Open) {
        if matches!(to, Open::Url(_)) {
            self.asked = true;
        }
        match to {
            Open::Home => self.go_home(),
            Open::Url(url) => {
                webview::navigate(&self.page, &url);
            }
            Open::Refused => self.form.with_nav(|n| n.refused(Refused::Address)),
            // "?" or "go" alone, or a search too long to send: nothing happens; the box keeps it.
            Open::Nothing => {}
        }
    }

    /// A navigation ended without success (`status`: the engine's WebErrorStatus): the look's own
    /// Internet Explorer says so ONLY when the main frame really shows no page for the address tried
    /// (`error::after_failed_end`; the review of 2026-12-08, B1 and B4): a download, a 204, Stop, a
    /// navigation replaced by a newer one leave the old page, and nothing is shown. Bevel95's own
    /// words and numbers only in the log.
    fn ended_without_page(&mut self, id: u64, status: i32, shown: Option<&str>) {
        let latest = self.navigation.as_ref().filter(|n| n.0 == id);
        let tried = latest.map(|n| n.1.clone());
        let what = error::after_failed_end(error::FailedEnd {
            page: error::shown_as_page(self.form.era),
            status,
            latest: latest.is_some(),
            tried: tried.as_deref(),
            shown,
            said_for: self.failed_at.as_deref(),
            asked: self.asked,
        });
        let yes = |b: bool| if b { "yes" } else { "no" };
        log(&format!(
            "explorer-web: a navigation ended without success (WebErrorStatus {status}; the latest one: {}; started by the person: {}; the page now shown is the address tried: {}): {}",
            yes(latest.is_some()),
            latest.map_or("not seen", |n| yes(n.2)),
            yes(tried.is_some() && tried.as_deref() == shown),
            what.words()
        ));
        let (Some(tried), Some(failure)) = (tried, what.failure()) else { return };
        if what.is_new() {
            self.failed_at = Some(tried.clone());
            self.asked = false;
        }
        match what {
            error::Shown::Page(_) | error::Shown::PageAgain(_) => {
                // Written only into the failed address's own empty document (`page_script`'s guard).
                webview::execute_script(&self.page, &error::page_script(&error::page(failure), &tried));
                // The written page is a new document: the classic scroll bars again.
                if self.form.classic {
                    webview::execute_script(&self.page, &scroll::page_script(self.theme));
                }
            }
            error::Shown::Box(_) => later(Later::CannotOpen(self.hwnd, error::message(failure, &tried))),
            error::Shown::Nothing => {}
        }
    }

    /// What the engine reported since the last tick. True if the window shows something new.
    fn take_events(&mut self) -> bool {
        let events = std::mem::take(&mut self.page.borrow_mut().events);
        let changed = !events.is_empty();
        for e in events {
            match e {
                Event::Ready => {
                    self.form.set_note(None);
                    self.place_page();
                    if self.form.classic {
                        webview::add_script(&self.page, &scroll::page_script(self.theme));
                    }
                    match self.first.take() {
                        // The engine goes where the page's link led, by its own rules.
                        Some(request) => request.give(&self.page),
                        None => self.go_home(),
                    }
                }
                Event::Failed(why) => {
                    log(&format!("explorer-web: {why}"));
                    self.form.with_nav(|n| n.completed());
                    self.form.set_note(Some(if why.contains("stopped") { ENGINE_STOPPED.into() } else { not_connected(webview::EnvFailure::UnknownVersion) }));
                }
                Event::Refused(what) => {
                    // Bevel95's own words only (no address: the log's rule).
                    log(match what {
                        Refused::PopUp => "explorer-web: a window a page opened by itself was refused",
                        Refused::Address => "explorer-web: a link of a kind not opened here was refused",
                        Refused::Program => "explorer-web: a link to another program was refused",
                    });
                    self.form.with_nav(|n| n.refused(what));
                }
                Event::Starting { uri, id, by_person } => {
                    self.form.with_nav(|n| n.starting(&uri));
                    self.navigation = Some((id, uri, by_person));
                }
                Event::Scroll(text) => {
                    if self.form.classic
                        && let Some(s) = PageScroll::parse(&text)
                    {
                        self.show_scroll(Some(s));
                    }
                }
                Event::ContextMenu(request) => later(Later::Menu(self.hwnd, request)),
                Event::ContentLoading => self.form.with_nav(|n| n.content_loading()),
                Event::SourceChanged => {
                    if let Some(s) = webview::source(&self.page) {
                        self.form.with_nav(|n| n.source_changed(&s));
                    }
                }
                Event::HistoryChanged => {
                    let (b, f) = webview::history(&self.page);
                    self.form.with_nav(|n| n.history_changed(b, f));
                }
                Event::TitleChanged => {
                    if let Some(t) = webview::title(&self.page) {
                        self.form.with_nav(|n| n.title_changed(&t));
                    }
                }
                Event::Completed { id, failed } => {
                    let (b, f) = webview::history(&self.page);
                    let title = webview::title(&self.page);
                    // A page shown from text keeps the engine's first address (about:blank), for
                    // which it reports no change: the address is read again here.
                    let source = webview::source(&self.page);
                    if failed.is_none() {
                        self.failed_at = None;
                    }
                    if let Some(status) = failed {
                        self.ended_without_page(id, status, source.as_deref());
                    }
                    // The visit as the engine reports it now (its title fresh, or none: a
                    // title left from the page before is not this page's).
                    let visit = if failed.is_none() { source.clone().map(|address| (address, title.clone().unwrap_or_default())) } else { None };
                    self.form.with_nav(|n| {
                        if let Some(s) = source
                            && (s != n.source || n.home_pending())
                        {
                            n.source_changed(&s);
                        }
                        n.completed();
                        n.history_changed(b, f);
                        if let Some(t) = title {
                            n.title_changed(&t);
                        }
                    });
                    // A page that finished loading is a visit (not the start page, not a
                    // failure: the engine's error page is not somewhere the person went).
                    // Kept in Bevel95's own history file only (`history`).
                    if let Some((address, title)) = visit
                        && !self.form.nav().at_home()
                    {
                        let kept = HISTORY.with(|h| h.borrow_mut().record(&address, &title, now_seconds()));
                        if kept {
                            save_history();
                        }
                    }
                }
                Event::StatusText => {
                    let t = webview::status_text(&self.page).unwrap_or_default();
                    self.form.with_nav(|n| n.status_text(&t));
                }
                Event::NewWindow(request) => later(Later::Open(Some(request))),
                // A window a page opened closes when its page asks; one the person opened asks
                // first (IE 4's and 5's question; the review's R5).
                Event::CloseRequested if self.opened_by_page => later(Later::Close(self.hwnd)),
                Event::CloseRequested => later(Later::AskClose(self.hwnd)),
            }
        }
        changed
    }
}

impl Hosted for Browser {
    type F = BrowserWindow;

    fn form(&self) -> &BrowserWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut BrowserWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Minimize => {
                if let Some(hwnd) = kit::hwnd::<Browser>() {
                    // SAFETY: our own window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::Maximize => kit::toggle_maximize::<Browser>(),
            Part::Close => kit::close::<Browser>(),
            Part::Icon => menu::track_window::<Browser>(Part::Icon, |f| f.era, false, false),
            Part::Menu(first) => menu_bar(first),
            Part::Tool(t) => tool(t),
            Part::Go => go(),
            Part::Address => {
                // The address bar takes the keyboard from the page.
                if let Some(hwnd) = kit::hwnd::<Browser>() {
                    // SAFETY: our own window.
                    unsafe { SetFocus(hwnd) };
                }
            }
            // The Links band, collapsed in the frame, opens its folder's pages as a list.
            Part::Links => links_menu(),
            // The lists beside Back and Forward and below the address (lot 4).
            Part::Arrow(t) => nav_list(t),
            Part::AddressList => address_list(),
            Part::Tab(i) => select_tab(i),
            Part::TabClose(i) => close_tab(i),
            Part::NewTab => run(Command::NewTab),
            Part::FavoritesStar => favorites_menu(),
            Part::Command(command) => run(command),
            // The scroll bars act on the press and the drag (`input_changed`).
            Part::Bar(_) => {}
        }
    }
    fn timers() -> &'static [(usize, u32)] {
        &[(LOGO, LOGO_MS)]
    }
    fn timer(&mut self, id: usize) -> bool {
        if id != LOGO {
            return false;
        }
        let events = self.take_events();
        let turned = self.form.tick();
        self.send_scroll();
        if events {
            // The status bar may have come or gone with a command; the pane keeps its place.
            self.place_page();
        }
        events || turned
    }
    fn closing(&mut self, _hwnd: HWND) {
        // The last window closed sets where the next run's first window opens.
        self.remember();
        webview::close(&self.page);
        ENV.with(|e| {
            if let Env::Starting(waiting) = &mut *e.borrow_mut() {
                waiting.retain(|(_, p)| !Rc::ptr_eq(p, &self.page));
            }
        });
    }
    /// A press, a drag or the wheel on Bevel95's scroll bar: the engine scrolls the page.
    fn input_changed(&mut self) {
        self.send_scroll();
    }
    fn minimized(&mut self, minimized: bool) {
        webview::show(&self.page, !minimized);
    }
    fn resized(&mut self, size: (i32, i32), maximized: bool) {
        self.form.resized(size, maximized);
        self.place_page();
    }
    fn placement_changed(hwnd: HWND) {
        kit::scope::<Browser, _>(hwnd, || kit::with::<Browser, _>(|b| webview::moved(&b.page)));
    }
    fn minimum_size(&self) -> (i32, i32) {
        (250, 200)
    }
    /// The bar's look or size changed: every window follows.
    fn look_changed() {
        let (era, look) = browser_look();
        for hwnd in kit::windows::<Browser>() {
            kit::scope::<Browser, _>(hwnd, || {
                kit::with::<Browser, _>(|b| {
                    b.form.set_look(era, browser_style());
                    b.scale = look.scale;
                    b.theme = look.theme;
                    // The inner bars' style in the new look's colors.
                    if b.form.classic {
                        b.classic_script();
                    }
                });
                if let Some(icon) = kit::with::<Browser, _>(|b| b.form.icon().clone()) {
                    kit::set_program_icons::<Browser>(&icon, &icon);
                }
                kit::retheme_with::<Browser>(look.clone(), |_, _, now| (now.left, now.top));
                kit::with::<Browser, _>(|b| b.place_page());
            });
        }
    }
}

/// A toolbar button was let go on.
fn tool(t: Tool) {
    kit::update::<Browser>(|b| match t {
        Tool::Back => {
            b.asked = true;
            webview::back(&b.page)
        }
        Tool::Forward => {
            b.asked = true;
            webview::forward(&b.page)
        }
        Tool::Stop => {
            webview::stop(&b.page);
            b.form.with_nav(|n| n.stopped());
        }
        Tool::Refresh if b.form.nav().at_home() => b.go_home(),
        Tool::Refresh => {
            b.asked = true;
            webview::reload(&b.page)
        }
        Tool::Home => b.go_home(),
        _ => {}
    });
}

/// Enter in the address bar, or 2000's Go: there, and the page takes the keyboard.
fn go() {
    kit::update::<Browser>(|b| {
        let to = to_open(&b.form.typed_address());
        b.form.address_sent();
        b.go(to);
        webview::focus(&b.page);
    });
}

fn run(command: Command) {
    match command {
        Command::Close => kit::close::<Browser>(),
        Command::StatusBar => kit::update::<Browser>(|b| {
            b.form.toggle_status_bar();
            b.place_page();
            b.remember();
        }),
        Command::Stop => tool(Tool::Stop),
        Command::Refresh => tool(Tool::Refresh),
        Command::Back => tool(Tool::Back),
        Command::Forward => tool(Tool::Forward),
        Command::Home => tool(Tool::Home),
        Command::ClassicScrollBars => kit::update::<Browser>(|b| {
            b.form.toggle_classic();
            b.classic_script();
            b.place_page();
            b.remember();
        }),
        // The page shown joins the favorites (the menu grays this where it cannot: the start
        // page, a kind of address a favorite may not hold).
        Command::AddFavorite => {
            let page = kit::with::<Browser, _>(|b| (b.form.nav().title.clone(), b.form.nav().source.clone()));
            if let Some((title, address)) = page
                && FAVORITES.with(|f| f.borrow_mut().add(&title, &address))
            {
                save_favorites();
                refresh_favorites();
            }
        }
        Command::OrganizeFavorites => open_organize(),
        Command::History => open_history(),
        Command::NewTab => {
            kit::update::<Browser>(|b| {
                if b.form.open_tab().is_some() {
                    b.go_home();
                    b.place_page();
                }
            });
        }
        Command::CloseTab => {
            let active = kit::with::<Browser, _>(|b| b.form.tabs.active()).unwrap_or(0);
            close_tab(active);
        }
        // A favorite in the menu: there, and the page takes the keyboard, as with Go.
        Command::Favorite(place) => {
            let address = FAVORITES.with(|f| f.borrow().flat().get(place).map(|flat| flat.favorite.url.clone()));
            if let Some(address) = address {
                kit::update::<Browser>(|b| {
                    b.go(Open::Url(address));
                    webview::focus(&b.page);
                });
            }
        }
    }
}

/// Every window's form shows the favorites as they are now (after an Add in one of them).
fn refresh_favorites() {
    let favorites = FAVORITES.with(|f| f.borrow().clone());
    for hwnd in kit::windows::<Browser>() {
        kit::scope::<Browser, _>(hwnd, || {
            kit::update::<Browser>(|b| b.form.favorites = favorites.clone());
        });
    }
}

/// The Links band was let go on: its folder's pages as a list under the band, in the look;
/// the chosen one is gone to. The band itself stays collapsed in the frame (its buttons in
/// the band are not in this pass).
fn links_menu() {
    let Some(hwnd) = kit::hwnd::<Browser>() else { return };
    let Some(look) = kit::look_of::<Browser>() else { return };
    let Some((rect, scale)) = kit::with::<Browser, _>(|b| (b.form.rect(Part::Links), b.scale)) else { return };
    let Some(rect) = rect else { return };
    let (favorites, urls): (Favorites, Vec<String>) = FAVORITES.with(|f| {
        let favorites = f.borrow();
        (favorites.clone(), favorites.links().iter().map(|link| link.url.clone()).collect())
    });
    let mut wr = RECT::default();
    // SAFETY: a plain query about our own window.
    unsafe { GetWindowRect(hwnd, &mut wr) };
    let (ox, oy) = kit::origin_of::<Browser>();
    let request = menu::Request {
        owner: hwnd,
        menu: menus::links_menu(&favorites),
        style: bevel_core::paint::MenuStyle::Popup,
        at: (wr.left + scale.at(rect.x + ox), wr.top + scale.at(rect.bottom() + oy)),
        above: Some(wr.top + scale.at(rect.y + oy)),
        titles: &[],
    };
    let ended = menu::track(&look, request);
    if let menu::Outcome::Chosen(place) = ended.outcome
        && let Some(address) = urls.get(place).cloned()
    {
        kit::scope::<Browser, _>(hwnd, || {
            kit::update::<Browser>(|b| {
                b.go(Open::Url(address));
                webview::focus(&b.page);
            })
        });
    }
    if let Some(msg) = ended.pending {
        menu::dispatch(&msg);
    }
}

/// A right-click in the page: Bevel95's own menu in the look, at the pointer; the chosen entry is
/// the engine's own command where it has one (carried out as the request is given back), else the
/// program's (Open: the link in this window).
fn context_menu(hwnd: HWND, request: MenuRequest) {
    let target = context::target_of(request.editable, request.link.is_some(), request.picture, request.selection);
    let offered: Vec<String> = request.commands.iter().map(|(n, _)| n.clone()).collect();
    let made = kit::scope::<Browser, _>(hwnd, || {
        let look = kit::look_of::<Browser>()?;
        let (menu, actions) = kit::with::<Browser, _>(|b| b.form.context_menu(target, offered, false))?;
        Some((look, menu, actions))
    });
    let Some((look, menu, actions)) = made else { return };
    let mut p = windows_sys::Win32::Foundation::POINT::default();
    let mut wr = RECT::default();
    // SAFETY: plain queries about the pointer and our own window.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
        GetWindowRect(hwnd, &mut wr);
    }
    // At the pointer when it is over the page view; else (the menu key) where the engine says.
    if let Some(view) = kit::scope::<Browser, _>(hwnd, || kit::with::<Browser, _>(|b| (b.form.view_rect(), b.scale))) {
        let (r, s) = view;
        let (x0, y0) = (wr.left + s.at(r.x), wr.top + s.at(r.y));
        let (x1, y1) = (wr.left + s.at(r.right()), wr.top + s.at(r.bottom()));
        if !(x0..x1).contains(&p.x) || !(y0..y1).contains(&p.y) {
            p.x = x0 + request.at.0;
            p.y = y0 + request.at.1;
        }
    }
    let req = menu::Request { owner: hwnd, menu, style: bevel_core::paint::MenuStyle::Popup, at: (p.x, p.y), above: Some(p.y), titles: &[] };
    let ended = menu::track(&look, req);
    let chosen = match ended.outcome {
        menu::Outcome::Chosen(i) => actions.get(i).copied().flatten(),
        _ => None,
    };
    let own = match chosen {
        Some(a) => match a.engine_names().iter().find_map(|n| request.command(n)) {
            Some(id) => {
                request.choose(id);
                None
            }
            None => Some(a),
        },
        None => None,
    };
    let link = request.link.clone();
    // Given back: the engine carries out its command now (or nothing).
    drop(request);
    match (own, link) {
        // Open: only a web address (or a file from a file page): the review's B2.
        (Some(Action::Open), Some(link)) => kit::scope::<Browser, _>(hwnd, || {
            kit::update::<Browser>(|b| {
                if page_link_allowed(&link, &b.form.nav().source) {
                    b.go(Open::Url(link));
                } else {
                    b.form.with_nav(|n| n.refused(Refused::Address));
                }
            })
        }),
        (Some(Action::SelectAll), _) => {
            kit::scope::<Browser, _>(hwnd, || kit::with::<Browser, _>(|b| webview::execute_script(&b.page, context::SELECT_ALL_SCRIPT)));
        }
        _ => {}
    }
    if let Some(msg) = ended.pending {
        menu::dispatch(&msg);
    }
}

fn menu_bar(first: usize) {
    // The menu shows the favorites as they are now (another window may have added one).
    refresh_favorites();
    let bar = menu::MenuBar {
        count: bevel_core::web::menus::titles_version(kit::with::<Browser, _>(|b| b.form.version).unwrap_or_default()).len(),
        title_rect: BrowserWindow::title_rect,
        menu: BrowserWindow::menu,
        show_menu: BrowserWindow::show_menu,
        back_to_bar: BrowserWindow::back_to_bar,
        reached_by_keyboard: BrowserWindow::reached_by_keyboard,
        selection: None,
    };
    if let Some(choice) = menu::track_bar::<Browser>(first, bar)
        && let Some(command) = kit::with::<Browser, _>(|b| b.form.command_at(choice.title, choice.row)).flatten()
    {
        run(command);
    }
}

/// Where Windows' cascade puts a new window (asked with an invisible overlapped window, as the
/// Calculator does, since the painted frame is a popup).
fn cascade(w: i32, h: i32) -> (i32, i32) {
    let mut rect = RECT::default();
    // SAFETY: a predefined window class, no owner; the window is destroyed right away.
    unsafe {
        let window = CreateWindowExW(
            WS_EX_NOACTIVATE,
            wide("STATIC").as_ptr(),
            std::ptr::null(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            0,
            w,
            h,
            null_mut(),
            null_mut(),
            null_mut(),
            std::ptr::null(),
        );
        if !window.is_null() {
            let read = GetWindowRect(window, &mut rect) != 0;
            DestroyWindow(window);
            if read {
                let work = look::main_screen().0;
                return (rect.left.min(work.right - w).max(work.left), rect.top.min(work.bottom - h).max(work.top));
            }
        }
    }
    let work = look::main_screen().0;
    (work.left, work.top)
}

/// Opens a browser window: at the start page, or at `first`.
fn open_window(first: Option<NewWindowRequest>) -> bool {
    let (era, look) = browser_look();
    // What the last window had (brief 124): its size, View's two switches; the first window of a
    // run also its place (if it still shows on a screen) and its being maximized. Further windows
    // cascade, as Windows put them.
    let r = REMEMBERED.with(std::cell::Cell::get);
    let only = kit::windows::<Browser>().is_empty();
    let mut form = BrowserWindow::new(era, r.size.unwrap_or(OPEN_SIZE));
    form.set_look(era, browser_style());
    form.status_bar = r.status_bar;
    form.classic = r.classic;
    form.favorites = FAVORITES.with(|f| f.borrow().clone());
    let page: Shared = Page::new();
    let kind = Kind::ResizableProgram { small: Some(form.icon().clone()), big: None };
    let scale = look.scale;
    let opened_by_page = first.is_some();
    let host = Browser { form, page: page.clone(), scale, theme: look.theme, hwnd: null_mut(), first, opened_by_page, failed_at: None, navigation: None, asked: false };
    let place = move |w: i32, h: i32| match r.place {
        Some((x, y)) if only && on_a_screen(x, y) => (x, y),
        _ => cascade(w, h),
    };
    let Some(hwnd) = kit::open_another(kind, host, look, place) else {
        log("explorer-web: a browser window could not be made");
        return false;
    };
    if only && r.maximized {
        kit::scope::<Browser, _>(hwnd, kit::toggle_maximize::<Browser>);
    }
    // SAFETY: our own window: its painting leaves the page view's child window alone.
    unsafe { SetWindowLongW(hwnd, GWL_STYLE, GetWindowLongW(hwnd, GWL_STYLE) | WS_CLIPCHILDREN as i32) };
    kit::scope::<Browser, _>(hwnd, || {
        kit::with::<Browser, _>(|b| {
            b.hwnd = hwnd;
            b.place_page();
        })
    });
    let ready = ENV.with(|e| match &mut *e.borrow_mut() {
        Env::Starting(waiting) => {
            waiting.push((hwnd, page.clone()));
            None
        }
        Env::Ready(env) => Some(Ok(*env)),
        Env::Failed(f) => Some(Err(*f)),
    });
    match ready {
        Some(Ok(env)) => webview::create_page(env, hwnd, &page),
        Some(Err(f)) => kit::scope::<Browser, _>(hwnd, || kit::update::<Browser>(|b| b.form.set_note(Some(not_connected(f))))),
        None => {}
    }
    true
}

/// A page asked to close the window the person opened: IE's question in the look's own window;
/// Yes closes it (if it is still open), No leaves it.
fn ask_close(hwnd: HWND) {
    if !kit::windows::<Browser>().contains(&hwnd) {
        return;
    }
    let Some(look) = kit::scope::<Browser, _>(hwnd, kit::look_of::<Browser>) else { return };
    let era = kit::scope::<Browser, _>(hwnd, || kit::with::<Browser, _>(|b| b.form.era)).unwrap_or(Era::Win98);
    let place = bevel_winkit::confirm::Place { look, era, kind: Kind::Dialog { owner: hwnd }, work: look::main_screen().0 };
    let yes: Box<dyn FnOnce()> = Box::new(move || close_window(hwnd));
    bevel_winkit::confirm::ask_choice(place, bevel_core::delete_confirm::Question::CloseWindow, false, yes, Box::new(|| {}));
}

/// A page could not be reached under 98's Internet Explorer 4: its message box, in the look's own
/// message window over the browser window (`web::error::message`).
fn cannot_open(hwnd: HWND, text: &str) {
    if !kit::windows::<Browser>().contains(&hwnd) {
        return;
    }
    let Some(look) = kit::scope::<Browser, _>(hwnd, kit::look_of::<Browser>) else { return };
    let era = kit::scope::<Browser, _>(hwnd, || kit::with::<Browser, _>(|b| b.form.era)).unwrap_or(Era::Win98);
    let place = bevel_winkit::confirm::Place { look, era, kind: Kind::Dialog { owner: hwnd }, work: look::main_screen().0 };
    bevel_winkit::confirm::show_message(place, error::MESSAGE_TITLE, text);
}

/// Closes the window `hwnd` if it is still one of the browser's (never another one of its kind).
fn close_window(hwnd: HWND) {
    if kit::windows::<Browser>().contains(&hwnd) {
        kit::scope::<Browser, _>(hwnd, kit::close::<Browser>);
    }
}

/// The environment is there (or not): the waiting windows get their page views (or the words
/// that there is none).
fn env_done(result: EnvResult) {
    let waiting = ENV.with(|e| {
        let mut e = e.borrow_mut();
        let waiting = match std::mem::replace(&mut *e, Env::Failed(webview::EnvFailure::UnknownVersion)) {
            Env::Starting(w) => w,
            other => {
                *e = other;
                Vec::new()
            }
        };
        if let EnvResult::Ready(env) = &result {
            *e = Env::Ready(*env);
        }
        waiting
    });
    match result {
        EnvResult::Ready(env) => {
            for (hwnd, page) in waiting {
                webview::create_page(env, hwnd, &page);
            }
        }
        EnvResult::Failed(why) => {
            log(&format!("explorer-web: {why}"));
            for (hwnd, _) in waiting {
                kit::scope::<Browser, _>(hwnd, || kit::update::<Browser>(|b| b.form.set_note(Some(not_connected(webview::EnvFailure::UnknownVersion)))));
            }
        }
    }
}

fn main() {
    // Where this run keeps its data, decided once, before anything is read or logged.
    if bevel_winkit::log::program_start().is_none() {
        return;
    }
    bevel_winkit::shell::start_in_profile();
    bevel_winkit::log::started();
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    bevel_winkit::font::extra::install();
    look::dpi_aware();
    bevel_winkit::com::init();
    load_remembered();
    load_favorites();
    load_history();
    // The engine starts once the person has opened the program (this is that moment); its first
    // page is Bevel95's own, from text: nothing is asked of anyone until the person goes somewhere.
    let folder = data_dir().join(webview::DATA_FOLDER);
    if let Err((failure, why)) = webview::create_environment(&folder, |r| later(Later::EnvDone(r))) {
        log(&format!("explorer-web: {why}"));
        ENV.with(|e| *e.borrow_mut() = Env::Failed(failure));
    }
    if !open_window(None) {
        return;
    }
    let mut msg = MSG::default();
    let _session = bevel_winkit::perf::Session::start();
    while !kit::windows::<Browser>().is_empty() {
        // SAFETY: the standard message loop.
        unsafe {
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                break;
            }
            let _event = bevel_winkit::perf::event(&msg, false);
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let todo = LATER.with(|q| std::mem::take(&mut *q.borrow_mut()));
        for l in todo {
            match l {
                Later::EnvDone(r) => env_done(r),
                Later::Open(first) => {
                    open_window(first);
                }
                Later::Close(hwnd) => close_window(hwnd),
                Later::AskClose(hwnd) => ask_close(hwnd),
                Later::Menu(hwnd, request) => context_menu(hwnd, request),
                Later::CannotOpen(hwnd, text) => cannot_open(hwnd, &text),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The start page asks nothing of anyone when it shows: no picture, script, frame or style is
    /// fetched for it; only its links go out, and only when clicked.
    #[test]
    fn the_start_page_fetches_nothing() {
        let page = START_PAGE.to_ascii_lowercase();
        assert!(page.contains("<title>bevel95 start page</title>"));
        for fetched in ["<img", "<script", "<iframe", "<frame", "<link", "<object", "<embed", "src=", "url(", "@import"] {
            assert!(!page.contains(fetched), "the start page would fetch something: {fetched}");
        }
        assert!(page.contains("href=\"https://web.archive.org/\""), "the Wayback Machine is on it");
        // It claims only what was measured (the engine talks to Microsoft by itself).
        assert!(!page.contains("nothing leaves"));
        assert!(page.contains("smartscreen"));
    }

    /// The engine's data folder is a folder of its own inside Bevel95's data folder (a test build's
    /// is a scratch folder: `test-scratch`).
    #[test]
    fn the_engine_keeps_its_data_in_a_folder_of_its_own() {
        let folder = data_dir().join(webview::DATA_FOLDER);
        assert_eq!(folder.parent(), Some(data_dir().as_path()));
        assert_ne!(webview::DATA_FOLDER, "");
    }
}

// ---- Lot 4: tabs, the Back/Forward and address lists, Organize Favorites, History ----

/// Brings tab `i` to the front: its page is gone to again (one engine view serves the
/// window; a tab remembers its address, `web::tabs`).
fn select_tab(i: usize) {
    kit::update::<Browser>(|b| {
        if let Some(url) = b.form.select_tab(i) {
            if url.is_empty() {
                b.go_home();
            } else {
                b.go(Open::Url(url));
            }
            b.place_page();
        }
    });
}

/// Closes tab `i`; the last one closes the window, as IE 7/8's did.
fn close_tab(i: usize) {
    let outcome = kit::with::<Browser, _>(|b| b.form.close_tab(i));
    match outcome {
        Some(TabClose::Last) => kit::close::<Browser>(),
        Some(TabClose::Closed) => {
            kit::update::<Browser>(|b| {
                let url = b.form.tabs.active_tab().url.clone();
                if url.is_empty() {
                    b.go_home();
                } else {
                    b.go(Open::Url(url));
                }
                b.place_page();
            });
        }
        _ => {}
    }
}

/// A popup menu under a part of the browser window; the chosen entry's place, if any.
fn popup_under(part: Part, menu: bevel_core::paint::Menu) -> Option<usize> {
    let hwnd = kit::hwnd::<Browser>()?;
    let look = kit::look_of::<Browser>()?;
    let (rect, scale) = kit::with::<Browser, _>(|b| (b.form.rect(part), b.scale))?;
    let rect = rect?;
    let mut wr = RECT::default();
    // SAFETY: a plain query about our own window.
    unsafe { GetWindowRect(hwnd, &mut wr) };
    let (ox, oy) = kit::origin_of::<Browser>();
    let request = menu::Request {
        owner: hwnd,
        menu,
        style: bevel_core::paint::MenuStyle::Popup,
        at: (wr.left + scale.at(rect.x + ox), wr.top + scale.at(rect.bottom() + oy)),
        above: Some(wr.top + scale.at(rect.y + oy)),
        titles: &[],
    };
    let ended = menu::track(&look, request);
    if let Some(msg) = ended.pending {
        menu::dispatch(&msg);
    }
    match ended.outcome {
        menu::Outcome::Chosen(place) => Some(place),
        _ => None,
    }
}

/// Back's or Forward's little arrow: the pages that way, nearest first.
fn nav_list(tool: Tool) {
    let list: Vec<(usize, String)> = kit::with::<Browser, _>(|b| {
        let entries = if tool == Tool::Back { b.form.stack.back_list() } else { b.form.stack.forward_list() };
        entries.iter().map(|(place, entry)| (*place, entry.label().to_string())).collect()
    })
    .unwrap_or_default();
    if list.is_empty() {
        return;
    }
    let labels: Vec<&str> = list.iter().map(|(_, label)| label.as_str()).collect();
    if let Some(chosen) = popup_under(Part::Arrow(tool), menus::stack_menu(&labels))
        && let Some(place) = list.get(chosen).map(|(place, _)| *place)
    {
        kit::update::<Browser>(|b| {
            if let Some(url) = b.form.stack.jump(place) {
                b.go(Open::Url(url));
                webview::focus(&b.page);
            }
        });
    }
}

/// The address box's list: the addresses typed and sent, newest first.
fn address_list() {
    let addresses: Vec<String> = kit::with::<Browser, _>(|b| b.form.typed.list().to_vec()).unwrap_or_default();
    if addresses.is_empty() {
        return;
    }
    if let Some(chosen) = popup_under(Part::AddressList, menus::address_menu(&addresses))
        && let Some(address) = addresses.get(chosen).cloned()
    {
        kit::update::<Browser>(|b| {
            let to = to_open(&address);
            b.go(to);
            webview::focus(&b.page);
        });
    }
}

/// The favorites star (IE 7/8): the Favorites menu as a popup.
fn favorites_menu() {
    refresh_favorites();
    let (version, favorites) = kit::with::<Browser, _>(|b| (b.form.version, b.form.favorites.clone())).unwrap_or_default();
    let title = if version == bevel_core::web::version::IeVersion::Ie4 { 4 } else { 3 };
    let state = menus::MenuState { status_bar: true, classic_scroll_bars: true, can_back: false, can_forward: false, can_add_favorite: true };
    let menu = menus::menu_version(version, title, state, &favorites);
    if let Some(row) = popup_under(Part::FavoritesStar, menu)
        && let Some(command) = menus::command_at_version(version, title, row, &favorites)
    {
        run(command);
    }
}

/// The Organize Favorites window, over the browser window that opened it.
struct Organize {
    form: OrganizeWindow,
}

impl Hosted for Organize {
    type F = OrganizeWindow;
    fn form(&self) -> &OrganizeWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut OrganizeWindow {
        &mut self.form
    }
    fn activate(part: organize::Part) {
        if matches!(part, organize::Part::Close | organize::Part::TitleClose) {
            kit::close::<Organize>();
        }
    }
    fn closing(&mut self, _hwnd: HWND) {
        if self.form.take_changed() {
            FAVORITES.with(|f| *f.borrow_mut() = self.form.favorites.clone());
            save_favorites();
            refresh_favorites();
        }
    }
}

fn open_organize() {
    let Some(owner) = kit::hwnd::<Browser>() else { return };
    let Some(look) = kit::look_of::<Browser>() else { return };
    let era = kit::with::<Browser, _>(|b| b.form.era).unwrap_or(Era::Win2000);
    let favorites = FAVORITES.with(|f| f.borrow().clone());
    let form = OrganizeWindow::new(era, favorites);
    let work = look::main_screen().0;
    let centered = move |w: i32, h: i32| (work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2);
    if kit::open_another(Kind::Dialog { owner }, Organize { form }, look, centered).is_none() {
        log("explorer-web: the Organize Favorites window could not be made");
    }
}

/// The History window, over the browser window that opened it.
struct HistoryHost {
    form: HistoryWindow,
}

thread_local! {
    /// The browser window the History window answers to (its Open goes there).
    static HISTORY_OWNER: std::cell::Cell<HWND> = const { std::cell::Cell::new(null_mut()) };
}

impl Hosted for HistoryHost {
    type F = HistoryWindow;
    fn form(&self) -> &HistoryWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut HistoryWindow {
        &mut self.form
    }
    fn activate(part: history_window::Part) {
        match part {
            history_window::Part::Close | history_window::Part::TitleClose => kit::close::<HistoryHost>(),
            history_window::Part::Open => {
                let url = kit::with::<HistoryHost, _>(|h| h.form.selected_url()).flatten();
                let owner = HISTORY_OWNER.with(|c| c.get());
                if let Some(url) = url
                    && kit::windows::<Browser>().contains(&owner)
                {
                    kit::scope::<Browser, _>(owner, || {
                        kit::update::<Browser>(|b| {
                            b.go(Open::Url(url));
                            webview::focus(&b.page);
                        })
                    });
                    kit::close::<HistoryHost>();
                }
            }
            history_window::Part::Clear => {
                // Forgetting everything asks first, as IE's did.
                use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONQUESTION, MB_YESNO, MessageBoxW};
                let owner = kit::hwnd::<HistoryHost>().unwrap_or(null_mut());
                let text = wide("Clear the whole history? Every visit Bevel95 kept will be forgotten.");
                let title = wide(history_window::TITLE);
                // SAFETY: our own window and terminated strings.
                let answer = unsafe { MessageBoxW(owner, text.as_ptr(), title.as_ptr(), MB_YESNO | MB_ICONQUESTION) };
                if answer == IDYES {
                    kit::update::<HistoryHost>(|h| h.form.clear());
                }
            }
            _ => {}
        }
    }
    fn closing(&mut self, _hwnd: HWND) {
        if self.form.take_changed() {
            HISTORY.with(|h| *h.borrow_mut() = self.form.history.clone());
            save_history();
        }
    }
}

fn open_history() {
    let Some(owner) = kit::hwnd::<Browser>() else { return };
    let Some(look) = kit::look_of::<Browser>() else { return };
    let era = kit::with::<Browser, _>(|b| b.form.era).unwrap_or(Era::Win2000);
    let history = HISTORY.with(|h| h.borrow().clone());
    // The person's offset from UTC, from Windows (Bias is minutes west of UTC).
    let offset = {
        use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
        let mut zone = TIME_ZONE_INFORMATION::default();
        // SAFETY: a valid out-pointer.
        unsafe { GetTimeZoneInformation(&mut zone) };
        i64::from(-zone.Bias) * 60
    };
    let form = HistoryWindow::new(era, history, now_seconds(), offset);
    HISTORY_OWNER.with(|c| c.set(owner));
    let work = look::main_screen().0;
    let centered = move |w: i32, h: i32| (work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2);
    if kit::open_another(Kind::Dialog { owner }, HistoryHost { form }, look, centered).is_none() {
        log("explorer-web: the History window could not be made");
    }
}
