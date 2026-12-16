//! Classic Alt-Tab on Windows (lot 3, 2026-12-16): the host side of the core's
//! switcher (`bevel_core::alt_tab` until the coordinator moves it to
//! `bevel_core::alt_tab`). The keyboard hook (`keys.rs`) takes only Alt+Tab and, while
//! the box stands, the keys that work it, and posts `WM_ALT_TAB` to the bar; this
//! module, on the bar's thread like the previews, shows the box as one layered,
//! topmost, never-activated window of our own, painted by the core at 1× and enlarged
//! by the size in force. Vista/7's thumbnails are DWM's (`DwmRegisterThumbnail`, as
//! `preview.rs` lays them), with the program's icon large where DWM gives none.
//!
//! Nothing of another program's is touched: no subclassing, no injected hook, no
//! system file. The windows listed are the taskbar's own rule
//! (`window_list::taskbar_windows`: visible, titled, not a tool window, not cloaked,
//! not the desktop), in the core's most-recently-used order. Choosing one brings it
//! forward the way clicking its task button does (`window_list::activate`, restoring
//! it if minimized, joining the input for one call if Windows refuses).
//!
//! The setting is `alt_tab = classic | windows` (classic by default, as `win_e`);
//! `set_enabled` is told it (and whether the look has a switcher) on every tick, and
//! switching it off takes the box away and stops the hook taking Alt+Tab at all. The
//! hook itself is the bar's existing one and goes away with the bar
//! (`keys::uninstall`); `close` here is for the bar's destroy and for the setting.
//!
//! Win+Tab is not taken: Flip 3D needs a real 3D scene to be itself (see the core),
//! so it stays the host Windows' own in every look.
//!
//! Era art comes from the user's own asset pack where it has any (Athrio's decision,
//! 2026-12-16; `era_assets`): a window with no icon of its own shows the era's
//! default application picture from `assets/<era>/alt-tab/icon-default.png`, and an
//! optional `alt-tab/sound-step.wav` is played as the choice steps (no era's Windows
//! played one, so a faithful pack has none and the switcher is silent). Without the
//! pack the core draws a neutral plain window by code. No Microsoft asset is shipped
//! or committed; the pack is extracted locally from the person's own media.
//!
//! shortcut: the box stands on the bar's monitor, centred, at the bar's size; a window
//! on another monitor is listed and chosen the same, only the box does not follow the
//! pointer there. Upgrade with the monitor under the pointer (or of the window in
//! front) when the bar learns other monitors.
//! shortcut: the box is opaque in Vista/7's dress, not glass over what is behind it.
//! Upgrade by reading the glass behind it like the previews (`glass::glass_over`).
//! shortcut: a click outside the box goes to the window under it and does not cancel
//! the box (Alt is still held; Esc or letting Alt go ends it). Upgrade with a mouse
//! hook is not planned: it would watch every click for this one box.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;

use bevel_core::alt_tab as core;
use bevel_core::era_assets::{ALT_TAB_ICON, ALT_TAB_SOUND, PackEra};
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::scale::Scale;
use bevel_core::text::{Font, Fonts};
use bevel_core::theme::{self, Theme};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
    DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LMENU, VK_RMENU};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_TOPMOST, IsIconic, KillTimer, MA_NOACTIVATE, RegisterClassW, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetTimer, SetWindowPos, ShowWindow, WM_LBUTTONDOWN,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

use crate::bar::with_app;
use crate::keys;
use crate::log::log_win32;
use crate::util::{point, wide};
use crate::window_list;

/// Posted by the keyboard hook to the bar: Alt+Tab or one of the open box's keys was
/// taken (`keys.rs`); wParam says which (`encode`). Registered by name, as the bar's
/// other private messages are.
pub static WM_ALT_TAB: crate::util::Private = crate::util::Private::new("Bevel95.Bar.AltTab");

/// The overlay window's class (registered by `window` at the first use, so no other
/// file has to know it; the coordinator may also register it with the bar's classes).
pub const ALT_TAB_CLASS: &str = "Bevel95AltTab";

/// The safety poll while the box stands: Alt let go with its release missed cancels
/// the box unchosen (the core's `tick`); 50 ms is soon enough to feel instant and
/// slow enough to cost nothing.
const POLL: usize = 1;
const POLL_MS: u32 = 50;

/// What the hook posts, in wParam. Kept as numbers so the hook's thread does no
/// allocation and no thinking beyond `core::decide_key`.
const KEY_OPEN: usize = 0;
const KEY_OPEN_SHIFT: usize = 1;
const KEY_STEP: usize = 2;
const KEY_STEP_SHIFT: usize = 3;
const KEY_CANCEL: usize = 4;
const KEY_ACTIVATE: usize = 5;
const KEY_LEFT: usize = 6;
const KEY_RIGHT: usize = 7;
const KEY_UP: usize = 8;
const KEY_DOWN: usize = 9;
const KEY_RELEASE_ALT: usize = 10;

/// A hook decision as the wParam to post, or `None` when nothing is posted (the key
/// passed, or was swallowed as a taken press's release).
pub fn encode(decision: core::KeyDecision) -> Option<usize> {
    use core::{Dir, KeyDecision};
    Some(match decision {
        KeyDecision::Open { shift: false } => KEY_OPEN,
        KeyDecision::Open { shift: true } => KEY_OPEN_SHIFT,
        KeyDecision::Step { shift: false } => KEY_STEP,
        KeyDecision::Step { shift: true } => KEY_STEP_SHIFT,
        KeyDecision::Cancel => KEY_CANCEL,
        KeyDecision::Activate => KEY_ACTIVATE,
        KeyDecision::Arrow(Dir::Left) => KEY_LEFT,
        KeyDecision::Arrow(Dir::Right) => KEY_RIGHT,
        KeyDecision::Arrow(Dir::Up) => KEY_UP,
        KeyDecision::Arrow(Dir::Down) => KEY_DOWN,
        KeyDecision::ReleaseAlt => KEY_RELEASE_ALT,
        KeyDecision::Pass | KeyDecision::Swallow => return None,
    })
}

/// The box while it stands: the windows in the core's order, what each shows, and
/// where the box is.
struct Open {
    windows: Vec<HWND>,
    titles: Vec<String>,
    icons: Vec<Option<Icon>>,
    /// Each window's DWM thumbnail (0: none; Vista/7 only, empty elsewhere), and
    /// whether it is of the client area only (not for a minimized window, as the
    /// previews lay theirs).
    thumbs: Vec<isize>,
    client_only: Vec<bool>,
    layout: core::Layout,
    /// The era whose asset pack this box draws from (`era_assets`).
    pack_era: PackEra,
    scale: Scale,
    theme: &'static Theme,
    fonts: (Font, Font),
    /// Where the box stands on the screen, in screen pixels.
    at: Rect,
}

struct State {
    hwnd: HWND,
    switcher: core::Switcher,
    open: Option<Open>,
    /// Where the pointer last was over the box (screen pixels of the box): the choice
    /// follows it only when it moves, so a still pointer never overrules the keyboard.
    pointer: Option<(i32, i32)>,
    /// The window in front at the last tick, for the MRU order.
    front: u64,
    epoch: Instant,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        hwnd: null_mut(),
        switcher: core::Switcher::new(),
        open: None,
        pointer: None,
        front: 0,
        epoch: Instant::now(),
    });
}

fn now_ms() -> u64 {
    STATE.with(|s| s.borrow().epoch.elapsed().as_millis() as u64)
}

/// Whether either Alt is really held now.
fn alt_held() -> bool {
    // SAFETY: plain queries.
    unsafe { GetAsyncKeyState(i32::from(VK_LMENU)) < 0 || GetAsyncKeyState(i32::from(VK_RMENU)) < 0 }
}

/// The setting and the look, told on every tick (as `keys::set_explore` is): whether
/// Alt+Tab is ours now. Switching it off takes the box away at once and the hook
/// stops taking Alt+Tab; switching it on only arms the hook.
pub fn set_enabled(on: bool) {
    keys::set_alt_tab(on);
    if !on {
        close();
    }
}

/// Every tick: the window in front is the most recent (so the order is a true MRU,
/// not only what the switcher itself chose). Cheap: one query, and a touch only when
/// the front changed.
pub fn tick() {
    let front = window_list::active_window() as u64;
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if front != 0 && front != s.front {
            s.front = front;
            if !s.switcher.is_open() {
                s.switcher.note_foreground(front);
            }
        }
    });
}

/// The hook took a key (`WM_ALT_TAB`, wParam from `encode`): open, step, cancel or
/// choose, on the bar's thread.
pub fn on_key(action: usize) {
    match action {
        KEY_OPEN => open(false),
        KEY_OPEN_SHIFT => open(true),
        KEY_STEP => step(false),
        KEY_STEP_SHIFT => step(true),
        KEY_CANCEL => finish(STATE.with(|s| s.borrow_mut().switcher.escape())),
        KEY_ACTIVATE => finish(STATE.with(|s| s.borrow_mut().switcher.release())),
        KEY_LEFT => arrow(core::Dir::Left),
        KEY_RIGHT => arrow(core::Dir::Right),
        KEY_UP => arrow(core::Dir::Up),
        KEY_DOWN => arrow(core::Dir::Down),
        // Alt let go: choose, unless the other Alt is still held (then the box stands
        // and that Alt's release will choose).
        KEY_RELEASE_ALT => {
            if !alt_held() {
                finish(STATE.with(|s| s.borrow_mut().switcher.release()));
            }
        }
        _ => {}
    }
}

fn step(shift: bool) {
    let outcome = STATE.with(|s| s.borrow_mut().switcher.tab(shift));
    if outcome == core::Outcome::Show {
        // The pack's optional step sound (absent in a faithful pack: silent).
        if let Some(era) = STATE.with(|s| s.borrow().open.as_ref().map(|o| o.pack_era)) {
            crate::era_assets::play(era, ALT_TAB_SOUND);
        }
    }
    finish(outcome);
}

fn arrow(dir: core::Dir) {
    let outcome = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let columns = s.open.as_ref().map_or(1, |o| o.layout.columns);
        s.switcher.arrow(dir, columns)
    });
    finish(outcome);
}

/// Carries out a core outcome: repaint, or take the box away and bring the chosen
/// window forward, or take it away unchosen.
fn finish(outcome: core::Outcome) {
    match outcome {
        core::Outcome::None => {
            // The box was already gone (a click beat the key): tell the hook, so its
            // next Alt+Tab opens afresh instead of stepping a box that is not there.
            if !STATE.with(|s| s.borrow().switcher.is_open()) {
                keys::alt_tab_closed();
            }
        }
        core::Outcome::Show => paint(),
        core::Outcome::Activate(id) => {
            close();
            if window_list::exists(id as HWND) {
                window_list::activate(id as HWND);
            }
        }
        core::Outcome::Cancel => close(),
    }
}

/// Takes the box away (the setting switched off, the bar ending, Esc, a choice made):
/// thumbnails unregistered, window hidden, the hook told. The window itself is kept
/// hidden for the next opening, as the previews keep theirs; it goes with the process.
pub fn close() {
    let (hwnd, open) = STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.switcher.close();
        s.pointer = None;
        (s.hwnd, s.open.take())
    });
    keys::alt_tab_closed();
    if hwnd.is_null() {
        return;
    }
    // SAFETY: our own window and its timer; thumbnails of ours.
    unsafe {
        KillTimer(hwnd, POLL);
        if let Some(open) = open {
            for &thumb in open.thumbs.iter().filter(|&&t| t != 0) {
                DwmUnregisterThumbnail(thumb);
            }
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

/// Alt+Tab: the box opens over the taskbar's windows in MRU order.
fn open(shift: bool) {
    if STATE.with(|s| s.borrow().switcher.is_open()) {
        step(shift);
        return;
    }
    // The look, the size, the screen and the letters, from the bar. The theme is the
    // one Bevel95's own windows draw with under the look (XP's dialog colours under
    // XP), as the core's painting expects.
    let Some((look, pack_era, scale, monitor, theme, fonts)) = with_app(|app| {
        let look = core::Look::of(app.era, app.bar_style)?;
        let pack_era = PackEra::of(app.era, app.bar_style);
        let fonts = (app.fonts().regular.clone(), app.fonts().bold.clone());
        Some((look, pack_era, app.scale, app.monitor, theme::windows_theme(app.theme), fonts))
    })
    .flatten() else {
        keys::alt_tab_closed();
        return;
    };
    // The taskbar's windows, front-to-back (its list is oldest first).
    let mut windows = window_list::taskbar_windows();
    windows.reverse();
    windows.retain(|&w| window_list::exists(w));
    if windows.is_empty() {
        keys::alt_tab_closed();
        return;
    }
    let current = window_list::active_window();
    let current = windows.contains(&current).then_some(current as u64);
    let snapshot: Vec<core::Entry> = windows
        .iter()
        .map(|&w| core::Entry { id: w as u64, title: window_list::title(w) })
        .collect();
    let titles: std::collections::HashMap<u64, String> = snapshot.iter().map(|e| (e.id, e.title.clone())).collect();
    let now = now_ms();
    let outcome = STATE.with(|s| s.borrow_mut().switcher.begin(snapshot, current, shift, now));
    if outcome != core::Outcome::Show {
        keys::alt_tab_closed();
        return;
    }
    // The snapshot in the core's order: windows, titles and real icons to match.
    let order: Vec<u64> = STATE.with(|s| s.borrow().switcher.entries().iter().map(|e| e.id).collect());
    let windows: Vec<HWND> = order.iter().map(|&id| id as HWND).collect();
    let titles: Vec<String> = order.iter().map(|id| titles.get(id).cloned().unwrap_or_default()).collect();
    let icons: Vec<Option<Icon>> = windows.iter().map(|&w| icon_of(w, look, pack_era)).collect();
    let screen = Rect::new(
        0,
        0,
        scale.old_fit(monitor.right - monitor.left),
        scale.old_fit(monitor.bottom - monitor.top),
    );
    let layout = core::layout(look, windows.len(), screen);
    let at = Rect::new(
        monitor.left + scale.at(layout.window.x),
        monitor.top + scale.at(layout.window.y),
        scale.len(layout.window.w),
        scale.len(layout.window.h),
    );
    let hwnd = window();
    if hwnd.is_null() {
        STATE.with(|s| s.borrow_mut().switcher.close());
        keys::alt_tab_closed();
        return;
    }
    // Vista/7: a live thumbnail of each window, where DWM gives one.
    let (mut thumbs, mut client_only) = (Vec::new(), Vec::new());
    if look.thumbnails() {
        for &w in &windows {
            let mut thumb = 0isize;
            // SAFETY: our window shows another program's window; DWM owns the
            // thumbnail until it is unregistered (`close`).
            if unsafe { DwmRegisterThumbnail(hwnd, w, &mut thumb) } < 0 {
                thumb = 0;
            }
            thumbs.push(thumb);
            // SAFETY: a plain query on another program's window.
            client_only.push(unsafe { IsIconic(w) } == 0);
        }
    }
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.pointer = None;
        s.open = Some(Open { windows, titles, icons, thumbs, client_only, layout, pack_era, scale, theme, fonts, at });
    });
    // An open menu of ours closes as the switcher takes over, as Windows' own does.
    crate::popup::close(false);
    paint();
    // SAFETY: our own window, shown without taking the focus, above everything; its
    // safety poll.
    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        SetTimer(hwnd, POLL, POLL_MS, None);
    }
    // A quick tap whose release beat the bar to it: Alt is already up, so the choice
    // is made now (the release message behind this one then finds no box and is
    // ignored). Holding Alt to look, or to click, keeps the box standing.
    if !alt_held() {
        finish(STATE.with(|s| s.borrow_mut().switcher.release()));
    }
}

/// A window's real icon at the size the look shows: the classic picture where the look
/// has one for its kind (as the previews ask), else the window's own large picture
/// (classic/XP's 32) or small one (Vista/7's label), else its program file's.
fn icon_of(hwnd: HWND, look: core::Look, pack_era: PackEra) -> Option<Icon> {
    let side = if look.thumbnails() { 16 } else { 32 };
    if let Some(icon) = with_app(|app| app.classic_window_picture(hwnd as u64, side)).flatten() {
        return Some(icon);
    }
    let own = if look.thumbnails() {
        window_list::small_icon_at(hwnd, 16).or_else(|| window_list::icon(hwnd, &window_list::program_path(hwnd)))
    } else {
        window_list::window_big_icon(hwnd).or_else(|| window_list::icon(hwnd, &window_list::program_path(hwnd)))
    };
    // No icon of its own: the era's default application picture from the user's pack,
    // where they extracted one; else the core's neutral plain window.
    own.or_else(|| crate::era_assets::picture(pack_era, ALT_TAB_ICON))
}

/// Our overlay window, made at the first use (null if Windows refused).
fn window() -> HWND {
    let hwnd = STATE.with(|s| s.borrow().hwnd);
    if !hwnd.is_null() {
        return hwnd;
    }
    let class = wide(ALT_TAB_CLASS);
    // SAFETY: a window of our own registered class, never activated. Registering a
    // class that is already registered (a second opening after a failure) fails and
    // is ignored: the class is ours either way.
    let hwnd = unsafe {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(alt_tab_proc),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if hwnd.is_null() {
        log_win32("CreateWindowExW(Alt-Tab)");
    } else {
        crate::glass::leave_out(hwnd);
        crate::peek::keep(hwnd);
        STATE.with(|s| s.borrow_mut().hwnd = hwnd);
    }
    hwnd
}

/// Paints the box as it now stands and lays the thumbnails over their places.
fn paint() {
    let Some((hwnd, at, picture, coverage, thumbs)) = STATE.with(|s| {
        let s = s.borrow();
        let open = s.open.as_ref()?;
        let shown: Vec<core::Shown> = (0..open.windows.len())
            .map(|i| core::Shown {
                title: &open.titles[i],
                icon: open.icons[i].as_ref(),
                thumbnail: open.thumbs.get(i).is_some_and(|&t| t != 0),
            })
            .collect();
        let mut fb = Framebuffer::new(open.layout.window.w, open.layout.window.h, 0xFF00_0000);
        let fonts = Fonts { regular: &open.fonts.0, bold: &open.fonts.1 };
        core::paint(&mut fb, open.theme, &fonts, &open.layout, &shown, s.switcher.selected().unwrap_or(0));
        // The box is opaque whole: every pixel's see-through share is full.
        let coverage = vec![255u8; fb.pixels.len()];
        let (picture, coverage) = crate::layered::enlarged(open.scale, &fb, &coverage);
        let thumbs: Vec<(isize, Rect, bool)> = open
            .thumbs
            .iter()
            .enumerate()
            .filter(|&(_, &t)| t != 0)
            .filter_map(|(i, &t)| {
                let thumb = open.layout.cells.get(i).and_then(|c| c.thumb)?;
                Some((t, open.scale.rect(thumb), open.client_only[i]))
            })
            .collect();
        Some((s.hwnd, open.at, picture, coverage, thumbs))
    }) else {
        return;
    };
    crate::layered::present(hwnd, at, &picture, &coverage);
    for (thumb, place, client_only) in thumbs {
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: RECT { left: place.x, top: place.y, right: place.right(), bottom: place.bottom() },
            opacity: 255,
            fVisible: 1,
            fSourceClientAreaOnly: i32::from(client_only),
            ..Default::default()
        };
        // SAFETY: a thumbnail of ours and its properties.
        unsafe { DwmUpdateThumbnailProperties(thumb, &props) };
    }
}

/// The pointer moved over the box to (x, y) of its screen pixels: the choice follows
/// it, but only when it actually moved.
fn pointer_at(x: i32, y: i32) {
    let outcome = STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.pointer == Some((x, y)) {
            return core::Outcome::None;
        }
        s.pointer = Some((x, y));
        let Some(open) = s.open.as_ref() else { return core::Outcome::None };
        let (lx, ly) = (open.scale.old_in(x, open.layout.window.w), open.scale.old_in(y, open.layout.window.h));
        match open.layout.hit(lx, ly) {
            Some(at) => s.switcher.hover(at),
            None => core::Outcome::None,
        }
    });
    if outcome == core::Outcome::Show {
        paint();
    }
}

/// A click on the box at (x, y) of its screen pixels: the entry under it is chosen
/// and brought forward at once.
fn click_at(x: i32, y: i32) {
    let outcome = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let Some(open) = s.open.as_ref() else { return core::Outcome::None };
        let (lx, ly) = (open.scale.old_in(x, open.layout.window.w), open.scale.old_in(y, open.layout.window.h));
        match open.layout.hit(lx, ly) {
            Some(at) => s.switcher.click(at),
            None => core::Outcome::None,
        }
    });
    finish(outcome);
}

/// The overlay's window procedure: never activated, the pointer moves and clicks
/// choose, the poll watches for a missed Alt release.
pub unsafe extern "system" fn alt_tab_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_TIMER if wparam == POLL => {
            let (now, held) = (now_ms(), alt_held());
            let outcome = STATE.with(|s| s.borrow_mut().switcher.tick(now, held));
            finish(outcome);
            return 0;
        }
        WM_MOUSEMOVE => {
            let (x, y) = point(lparam);
            pointer_at(x, y);
            return 0;
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point(lparam);
            click_at(x, y);
            return 0;
        }
        _ => {}
    }
    // SAFETY: default handling.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::encode;
    use bevel_core::alt_tab::{Dir, KeyDecision};

    /// Every decision the hook can post has its own number, and the ones it does not
    /// post have none.
    #[test]
    fn decisions_encode_distinctly() {
        let posted = [
            KeyDecision::Open { shift: false },
            KeyDecision::Open { shift: true },
            KeyDecision::Step { shift: false },
            KeyDecision::Step { shift: true },
            KeyDecision::Cancel,
            KeyDecision::Activate,
            KeyDecision::Arrow(Dir::Left),
            KeyDecision::Arrow(Dir::Right),
            KeyDecision::Arrow(Dir::Up),
            KeyDecision::Arrow(Dir::Down),
            KeyDecision::ReleaseAlt,
        ];
        let mut numbers: Vec<usize> = posted.iter().map(|&d| encode(d).expect("posted")).collect();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), posted.len());
        assert_eq!(encode(KeyDecision::Pass), None);
        assert_eq!(encode(KeyDecision::Swallow), None);
    }
}
