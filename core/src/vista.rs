//! Windows Vista Basic's taskbar (2026-12-09), Bevel95's Vista bar style: laid out into the same
//! `BarLayout` the classic and XP bars fill, so every click, drag, tooltip and the Quick Launch
//! band's "»" list work as there; painted from Vista's own pictures (bevel-art `vista/...`: the
//! Reference PC's `aero.msstyles`, premultiplied as stored) and Windows' own letters (Segoe UI 9 pt
//! with ClearType, the stored letters of the 7 style: `text::segoe`).
//!
//! Measured on the Reference PC's captures at 800x600 (`private/reference/refs/vm/vista`): the bar
//! 30 rows, the one picture repeated across (no fades); the orb the theme's own picture laid at
//! x 0 eight rows above the bar (its lower rows below the screen); Quick Launch's buttons 23 wide from
//! x 62, the task buttons from x 160 over the bar's whole height, 151 wide at most (the picture's
//! first and last columns are see-through: 149 seen, 2 between), sharing the room down to 41 (the
//! icon alone), then paging with the small arrows (17 wide) before the notification area; a
//! button's icon 10 in and 7 down, its label 30 in; a group's count before the program's name and a
//! small white arrow at its right; the notification area without a picture of its own, its arrow
//! for hidden icons at its left (19x20, 5 down), the icons 18 apart, 7 down; the clock in one line,
//! its letters ending 13 before the screen's edge.
//!
//! PROVISIONAL, and listed in decisions.md ("Windows Vista look"): the task buttons' start when
//! Quick Launch is off (not captured); the system's icons (network, speaker) last after a gap (Vista's,
//! the battery among them when the PC has one); the page arrows under the
//! pointer and pressed (their normal picture: not captured); a flashing button's rate (the classic
//! one; the theme's flash picture is Vista's own, never captured flashing); a group made whenever
//! the `group` setting asks (Vista grouped only when the bar was full).

use crate::art::Look;
use crate::art_file::Pic as ArtPic;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::layout::{self, BarLayout};
use crate::paint::{Bar, LiveIcon, PointerPart, TaskState};
use crate::quick_launch::{Band, Control, Layout as QuickLayout, Shape};
use crate::text::{Font, Fonts};
use crate::theme::WINVISTA;

/// The bar's height.
pub const H: i32 = 30;
/// The Start button's part of the bar (for pointing): the orb's round picture shows from x 8 to 51.
pub const START_W: i32 = 54;
/// The orb's part inside the bar: 60 wide, its 30 rows a state (cut from the captures: Windows lays
/// the theme's own picture at x 0, 8 rows above the bar, as a window of its own).
pub const ORB_W: i32 = 60;
/// Quick Launch: the first button at x 62, 23 apart, over the bar's height (the picture's own
/// see-through rows); an icon 3 in and 7 down (its 16 rows; Show desktop's 13 rows from 9).
pub const QUICK_X: i32 = 62;
pub const QUICK_W: i32 = 23;
pub const QUICK_ICON_X: i32 = 3;
pub const QUICK_ICON_Y: i32 = 7;
/// Where the task buttons start while Quick Launch shows (Vista's band keeps its width: 3 icons
/// and its chevron), and where they start without it (PROVISIONAL: not captured).
pub const TASKS_X: i32 = 160;
pub const TASKS_X_ALONE: i32 = 56;
/// The chevron (17 wide) ends 2 before the task buttons.
pub const CHEVRON_W: i32 = 17;
pub const CHEVRON_AFTER: i32 = 2;
/// A task button's icon and label (from the button's picture's left column).
pub const TASK_ICON_X: i32 = 10;
pub const TASK_ICON_Y: i32 = 7;
pub const TASK_LABEL_X: i32 = 30;
/// A label is cut short ("...") to the room from its start to 14 before the picture's right edge
/// (found on the captures' cut labels: in a 94-wide button "Untitle..." and "Calcula..." fit, 50
/// wide at most, "Untitled..." only in the 95-wide one; in a 117-wide one "Untitled - P..."), less
/// a group's arrow's room (PROVISIONAL).
const TASK_LABEL_RIGHT: i32 = 14;
const GROUP_ARROW_ROOM: i32 = 12;
/// The labels' capital letters and digits stand on rows 10 to 18 (the captures: "Untitled -
/// Notepad", the clock).
pub const CAPS_TOP: i32 = 10;
/// The notification area: the arrow at its left (19x20, 5 down), the icons from 2 in (after the
/// arrow's 18), 18 apart, 7 down; the clock's part as wide as the widest time and 18, its letters
/// ending 13 before the area's right edge.
pub const TRAY_ICON_X: i32 = 2;
pub const TRAY_STEP: i32 = 18;
pub const TRAY_ICON_Y: i32 = 7;
pub const ARROW_W: i32 = 19;
pub const ARROW_H: i32 = 20;
pub const ARROW_Y: i32 = 5;
pub const CLOCK_EXTRA: i32 = 18;
/// The system's icons (the network, the speaker) stand apart from the programs' after a gap of 10
/// (the capture: the last program icon's slot ends at 687, the network's starts at 697).
pub const SYSTEM_GAP: i32 = 10;
pub const CLOCK_RIGHT: i32 = 13;
/// A group's arrow: 7, 5, 3 and 1 white columns on rows 13 to 16, its right column 5 before the
/// picture's right edge (the captures' "10 Notepad": a pushed-in button's a pixel right and down).
const GROUP_ARROW_Y: i32 = 13;
const GROUP_ARROW_RIGHT: i32 = 4;
const WHITE: u32 = 0xFFFF_FFFF;

const BAR_PIC: ArtPic = crate::art::pic_exactly::<{ 30 * 4 }>("vista/bar", Look::Vista);
const ORB_PIC: ArtPic = crate::art::pic_exactly::<{ 60 * 90 * 4 }>("vista/orb", Look::Vista);
const TASK_PIC: ArtPic = crate::art::pic_exactly::<{ 134 * 174 * 4 }>("vista/task-button-pm", Look::Vista);
const FLASH_PIC: ArtPic = crate::art::pic_exactly::<{ 134 * 29 * 4 }>("vista/task-flash-pm", Look::Vista);
const ARROW_PIC: ArtPic = crate::art::pic_exactly::<{ 19 * 60 * 4 }>("vista/tray-arrow-pm", Look::Vista);
const ARROW_OPEN_PIC: ArtPic = crate::art::pic_exactly::<{ 19 * 60 * 4 }>("vista/tray-arrow-open-pm", Look::Vista);
const QUICK_PIC: ArtPic = crate::art::pic_exactly::<{ 13 * 174 * 4 }>("vista/quick-button-pm", Look::Vista);
const CHEVRON_PIC: ArtPic = crate::art::pic_exactly::<{ 17 * 90 * 4 }>("vista/quick-chevron", Look::Vista);
const PAGE_PIC: ArtPic = crate::art::pic_exactly::<{ 17 * 30 * 4 }>("vista/page-arrows", Look::Vista);
const SHOW_DESKTOP_PIC: ArtPic = crate::art::pic_exactly::<{ 16 * 13 * 4 }>("vista/quick-show-desktop", Look::Vista);

/// The task button's sizing margins (left, right, top, bottom) and the Quick Launch button's.
const TASK_MARGINS: (i32, i32, i32, i32) = (5, 5, 15, 13);
const QUICK_MARGINS: (i32, i32, i32, i32) = (6, 6, 15, 13);

/// An RGBA picture `w` wide as an `Icon` (its pixels as stored: premultiplied for the `-pm` ones).
fn icon_of(bytes: impl AsRef<[u8]>, w: i32) -> Icon {
    let bytes = bytes.as_ref();
    let pixels: Vec<u32> = bytes.chunks(4).map(|p| u32::from(p[3]) << 24 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])).collect();
    Icon { width: w, height: pixels.len() as i32 / w.max(1), pixels }
}

/// Paints state `state` (of `states` stacked) of a premultiplied theme picture over `r`, its sizing
/// margins kept and the middle stretched nearest, as Vista's theme engine draws (columns from the
/// source column under each one's centre, `seven::stretch_index`: found on the 41-wide buttons of a
/// full bar; rows by Windows' rounding for rows, `xp::theme_row`).
pub fn paint_pm(fb: &mut Framebuffer, pic: &Icon, states: i32, state: i32, margins: (i32, i32, i32, i32), r: Rect) {
    let sh = pic.height / states.max(1);
    let (l, rt, t, b) = margins;
    for y in 0..r.h {
        let sy = state * sh + crate::xp::theme_row(y, r.h, sh, t, b, false);
        for x in 0..r.w {
            let sx = crate::seven::stretch_index(x, r.w, pic.width, l, rt);
            let (fx, fy) = (r.x + x, r.y + y);
            if fx >= 0 && fy >= 0 && fx < fb.width && fy < fb.height {
                fb.over_premultiplied(fx, fy, pic.pixels[(sy * pic.width + sx) as usize]);
            }
        }
    }
}

/// Lays a picture at its own size at (x, y): premultiplied (`pm`) or opaque.
fn lay(fb: &mut Framebuffer, pic: &Icon, sy0: i32, h: i32, x: i32, y: i32, pm: bool) {
    for yy in 0..h {
        for xx in 0..pic.width {
            let p = pic.pixels[((sy0 + yy) * pic.width + xx) as usize];
            let (fx, fy) = (x + xx, y + yy);
            if fx < 0 || fy < 0 || fx >= fb.width || fy >= fb.height {
                continue;
            }
            if pm {
                fb.over_premultiplied(fx, fy, p);
            } else if p >> 24 != 0 {
                fb.set(fx, fy, p | 0xFF00_0000);
            }
        }
    }
}

/// Windows' own letters on the Vista bar: Segoe UI 9 pt with ClearType at 96 DPI (12 px).
pub fn letters() -> &'static Font {
    crate::text::segoe(12, false)
}

/// The row a line of `font` is drawn from so that its capitals stand on `CAPS_TOP`.
fn text_y(font: &Font) -> i32 {
    let g = font.glyph('N');
    let ink_top = (0..font.height).find(|&row| (0..g.ink_w).any(|c| g.ink[(row * g.ink_w + c) as usize])).unwrap_or(0);
    CAPS_TOP - ink_top
}

/// The notification area for `icons` icons and the clock: right-aligned, the bar's height, the
/// arrow's place at its left when `arrow`.
fn tray(width: i32, icons: usize, system: usize, clock: &str, widest: &str, arrow: bool) -> (layout::TrayWell, Option<Rect>) {
    if clock.is_empty() && icons == 0 && !arrow {
        let empty = Rect::new(width, 0, 0, H);
        return (layout::TrayWell { well: empty, tray: Vec::new(), clock: empty, number: None }, None);
    }
    let font = letters();
    let clock_w = if clock.is_empty() { 6 } else { font.measure(widest).max(font.measure(clock)) + CLOCK_EXTRA };
    let first = TRAY_ICON_X + if arrow { TRAY_STEP } else { 0 };
    let system = system.min(icons);
    // (the gap only between programs' icons and the system's)
    let gap = if system > 0 && system < icons { SYSTEM_GAP } else { 0 };
    let w = first + icons as i32 * TRAY_STEP + gap + clock_w;
    let x = width - w;
    let at = |i: usize| x + first + i as i32 * TRAY_STEP + if i >= icons - system { gap } else { 0 };
    let tray = (0..icons).map(|i| Rect::new(at(i), TRAY_ICON_Y, 16, 16)).collect();
    let clock = Rect::new(x + first + icons as i32 * TRAY_STEP + gap, 0, clock_w, H);
    let arrow = arrow.then(|| Rect::new(x, ARROW_Y, ARROW_W, ARROW_H));
    (layout::TrayWell { well: Rect::new(x, 0, w, H), tray, clock, number: None }, arrow)
}

/// Quick Launch's band on Vista's bar: its buttons from `QUICK_X`, the task buttons from
/// `TASKS_X` (Vista's locked band keeps its width); the icons that do not fit before the chevron go
/// to its list ("»"), as on Windows 2000's and XP's bands.
pub fn quick_layout(tasks_right: i32, shape: &Shape) -> QuickLayout {
    let n = shape.icons;
    let tasks_left = TASKS_X.min(tasks_right).max(START_W);
    let room = tasks_left - QUICK_X;
    let at = |i: usize| Rect::new(QUICK_X + i as i32 * QUICK_W, 0, QUICK_W, H);
    let (shown, chevron) = if n as i32 * QUICK_W <= room {
        (n, None)
    } else {
        let c = Rect::new(tasks_left - CHEVRON_AFTER - CHEVRON_W, 0, CHEVRON_W, H);
        let k = (((c.x - QUICK_X).max(0) / QUICK_W) as usize).min(n);
        (k, Some(c))
    };
    let end = chevron.map_or(QUICK_X + shown as i32 * QUICK_W, |c| c.right());
    QuickLayout {
        rect: Rect::new(START_W, 0, tasks_left - START_W, H),
        line: START_W,
        grip: START_W,
        buttons: (0..shown).map(at).collect(),
        view: (QUICK_X, end),
        left: None,
        right: None,
        chevron,
        hidden: (shown..n).collect(),
        scroll: 0,
        max_scroll: 0,
        width: tasks_left - START_W,
        min_width: tasks_left - START_W,
        max_width: tasks_left - START_W,
        // Locked, as Vista ships: no grip.
        end_line: tasks_left,
        end_grip: tasks_left,
        tasks_right: tasks_right.max(tasks_left),
        tray_line: None,
    }
}

/// Where everything of `bar` goes on a Vista bar `width` wide.
pub fn bar_layout(_fonts: &Fonts, width: i32, bar: &Bar) -> BarLayout {
    let _layout = crate::perf::layout_pass();
    let start = Rect::new(0, 0, START_W, H);
    let (w, arrow) = tray(width, bar.tray.len(), bar.system_icons, &bar.clock, &bar.clock_widest, bar.xp_arrow.is_some());
    let tasks_right = w.well.x;
    let quick = bar.quick_launch.as_ref().map(|q| quick_layout(tasks_right, &q.shape()));
    let left = quick.as_ref().map_or(TASKS_X_ALONE, |q| q.rect.right());
    let (tasks, first_task, scroll) = task_buttons(left, tasks_right, bar.tasks.len(), bar.row);
    BarLayout {
        start,
        tasks,
        first_task,
        scroll,
        well: w.well,
        tray: w.tray,
        clock: w.clock,
        number: None,
        quick,
        task_band: None,
        pinned: Vec::new(),
        show_desktop: None,
        tray_arrow: arrow,
        task_pages: Vec::new(),
        language: None,
        aero: bar.seven_glass.is_some(),
    }
}

/// The task buttons from `left` to `right`: 151 wide while there is room; else the room shared, the
/// columns left over given one each to the last buttons (the captures: five buttons in 471 columns
/// are 94, 94, 94, 94, 95; four are 117, 118, 118, 118); narrower than 41 (the icon alone), pages
/// with the arrows before the notification area (`layout::task_buttons_in`).
pub fn task_buttons(left: i32, right: i32, count: usize, row: usize) -> (Vec<Rect>, usize, Option<layout::TaskScroll>) {
    let t = &WINVISTA.task;
    let room = (right - left).max(0);
    let n = count as i32;
    if count == 0 || room / n < t.min_width {
        return layout::task_buttons_in(&WINVISTA, left, right, count, row);
    }
    if room / n >= t.width {
        return ((0..n).map(|i| Rect::new(left + i * t.width, 0, t.width, H)).collect(), 0, None);
    }
    let (base, extra) = (room / n, room % n);
    let w = |i: i32| base + i32::from(i >= n - extra);
    let mut x = left;
    let rects = (0..n)
        .map(|i| {
            let r = Rect::new(x, 0, w(i), H);
            x += w(i);
            r
        })
        .collect();
    (rects, 0, None)
}

/// The task button's state in TaskBand::Toolbar's picture (0-based: normal, under the pointer,
/// pressed, -, in front, in front under the pointer); a button held down shows pressed, in front or
/// not.
pub fn task_state(front: bool, hot: bool, pressed: bool) -> i32 {
    match (front, hot, pressed) {
        (_, _, true) => 2,
        (true, true, false) => 5,
        (true, false, false) => 4,
        (false, true, false) => 1,
        (false, false, false) => 0,
    }
}

/// What a task button shows: `None` the flashing picture, else its state (`task_state`).
fn task_look(task: &crate::paint::Task, hot: bool, pressed: bool) -> Option<i32> {
    if task.state == TaskState::Flashing && !hot && !pressed {
        None
    } else {
        Some(task_state(task.state != TaskState::Normal, hot, pressed))
    }
}

/// How far a button's icon and label move right and down in its look: one pixel held down and in
/// front, under the pointer or not (the captures of Calculator's button pressed and Paint's in front),
/// none otherwise.
fn content_shift(look: Option<i32>) -> i32 {
    i32::from(matches!(look, Some(2 | 4 | 5)))
}

/// Paints the Vista bar (the framebuffer `H` tall) and returns where everything went.
pub fn paint_bar(fb: &mut Framebuffer, fonts: &Fonts, bar: &Bar) -> BarLayout {
    let layout = bar_layout(fonts, fb.width, bar);
    // The bar: its one column repeated. With Aero glass behind it
    // (`bar.seven_glass`, the captured backdrop blurred and coloured as
    // DWM did), the column stands over the glass as Vista's dark
    // translucent bar did: the column's colour at 62% over the glass,
    // its top highlight row kept whole. Without glass: Vista Basic,
    // the column opaque (Athrio's test 2026-12-19: Vista never had
    // glass at all, which read as broken Aero).
    let column = icon_of(BAR_PIC.bytes(), 1);
    for y in 0..H.min(fb.height) {
        let p = column.pixels[y as usize] | 0xFF00_0000;
        for x in 0..fb.width {
            let under = bar.seven_glass.as_ref().and_then(|g| {
                (x < g.width && y < g.height).then(|| g.pixels[(y * g.width + x) as usize])
            });
            let px = match under {
                Some(g) if y > 0 => {
                    let mix = |a: u32, b: u32| (a * 62 + b * 38) / 100;
                    0xFF00_0000
                        | mix((p >> 16) & 0xFF, (g >> 16) & 0xFF) << 16
                        | mix((p >> 8) & 0xFF, (g >> 8) & 0xFF) << 8
                        | mix(p & 0xFF, g & 0xFF)
                }
                _ => p,
            };
            fb.set(x, y, px);
        }
    }
    if let (Some(band), Some(q)) = (&layout.quick, &bar.quick_launch) {
        paint_quick(fb, band, q);
    }
    let font = letters();
    let shown: Vec<(usize, &crate::paint::Task, Rect)> = bar
        .tasks
        .iter()
        .skip(layout.first_task)
        .zip(&layout.tasks)
        .enumerate()
        .map(|(i, (task, &r))| (i, task, Rect { x: bar.task_x.get(i).copied().unwrap_or(r.x), ..r }))
        .collect();
    let on_top = |i: usize| bar.task_on_top == Some(i);
    for &(i, task, r) in shown.iter().filter(|s| !on_top(s.0)).chain(shown.iter().filter(|s| on_top(s.0))) {
        let index = layout.first_task + i;
        let hot = bar.pointer == Some(PointerPart::Task(index));
        let windows = bar.task_windows.get(index).copied().unwrap_or(1);
        paint_task(fb, font, r, task, windows, hot, hot && bar.pointer_down);
    }
    if let Some(s) = layout.scroll {
        let pic = icon_of(PAGE_PIC.bytes(), 17);
        lay(fb, &pic, 0, H, s.up.x, 0, false);
    }
    paint_tray(fb, &layout, bar);
    // The orb last (its part inside the bar).
    let orb = icon_of(ORB_PIC.bytes(), ORB_W);
    lay(fb, &orb, orb_state(bar) * H, H, 0, 0, false);
    layout
}

/// The orb's state for `bar`: 0 normal, 1 under the pointer, 2 pressed (also while the Start
/// menu is open).
pub fn orb_state(bar: &Bar) -> i32 {
    match (bar.start_pressed, bar.pointer == Some(PointerPart::Start), bar.pointer_down) {
        (true, ..) | (false, true, true) => 2,
        (false, true, false) => 1,
        _ => 0,
    }
}

/// The orb stands out `ORB_TOP_H` rows above the bar (Windows draws it as a window of its own, the
/// theme's 872 laid 8 rows above the bar's top): those rows, `ORB_W` wide, from the screen's left.
pub const ORB_TOP_H: i32 = 8;
const ORB_TOP_PIC: ArtPic = crate::art::pic_exactly::<{ 60 * 24 * 4 }>("vista/orb-top-pm", Look::Vista);

/// Lays the orb's rows above the bar in `state` (`orb_state`) over `fb` (`ORB_W` x `ORB_TOP_H`),
/// premultiplied as stored: over black and over white they give the platform's see-through shares.
pub fn paint_orb_top(fb: &mut Framebuffer, state: i32) {
    lay(fb, &icon_of(ORB_TOP_PIC.bytes(), ORB_W), state.clamp(0, 2) * ORB_TOP_H, ORB_TOP_H, 0, 0, true);
}

/// A task button over the bar's height: its state of the theme's picture (or the flashing one), its
/// icon, its white label cut short with "...", and for a group of windows the small arrow.
fn paint_task(fb: &mut Framebuffer, font: &Font, r: Rect, task: &crate::paint::Task, windows: usize, hot: bool, pressed: bool) {
    let whole = Rect::new(r.x, 0, r.w, H);
    let look = task_look(task, hot, pressed);
    match look {
        None => paint_pm(fb, &icon_of(FLASH_PIC.bytes(), 134), 1, 0, TASK_MARGINS, whole),
        Some(state) => paint_pm(fb, &icon_of(TASK_PIC.bytes(), 134), 6, state, TASK_MARGINS, whole),
    }
    let d = content_shift(look);
    let x = match &task.icon {
        Some(icon) => {
            fb.draw_icon(icon, r.x + TASK_ICON_X + d, TASK_ICON_Y + d);
            r.x + TASK_LABEL_X + d
        }
        None => r.x + TASK_ICON_X + d,
    };
    let group = windows > 1;
    let right = r.right() - TASK_LABEL_RIGHT + d - if group { GROUP_ARROW_ROOM } else { 0 };
    if right > x {
        let text = font.elide(&task.title, right - x);
        font.draw(fb, x, text_y(font) + d, &text, WHITE);
    }
    if group && r.w >= TASK_LABEL_X + GROUP_ARROW_ROOM {
        let ax = r.right() - GROUP_ARROW_RIGHT - 7 + d;
        for (k, row) in (0..4).enumerate() {
            let k = k as i32;
            for c in k..7 - k {
                fb.set(ax + c, GROUP_ARROW_Y + row + d, WHITE);
            }
        }
    }
}

/// Quick Launch: each button's picture under the pointer or held (its normal state draws nothing),
/// the icons, the chevron with its list's state.
fn paint_quick(fb: &mut Framebuffer, band: &QuickLayout, q: &Band) {
    let button = icon_of(QUICK_PIC.bytes(), 13);
    for (i, r) in band.buttons.iter().enumerate() {
        let state = if q.pressed == Some(i) {
            Some(2)
        } else if q.hot == Some(i) {
            Some(1)
        } else {
            None
        };
        if let Some(state) = state {
            paint_pm(fb, &button, 6, state, QUICK_MARGINS, Rect::new(r.x, 0, r.w, H));
        }
        if let Some(Some(icon)) = q.icons.get(i) {
            fb.draw_icon(icon, r.x + QUICK_ICON_X, QUICK_ICON_Y);
        }
    }
    if let Some(r) = band.chevron {
        let state = if q.pressed_control == Some(Control::Chevron) || q.list_open {
            2
        } else if q.hot_control == Some(Control::Chevron) {
            1
        } else {
            0
        };
        lay(fb, &icon_of(CHEVRON_PIC.bytes(), CHEVRON_W), state * H, H, r.x, 0, false);
    }
}

/// Quick Launch's Show desktop on Vista's band: Vista's picture, 16x16 with its three see-through
/// rows above and below the 13 cut.
pub fn show_desktop_picture() -> Icon {
    let cut = icon_of(SHOW_DESKTOP_PIC.bytes(), 16);
    let mut pixels = vec![0u32; 16 * 16];
    pixels[2 * 16..15 * 16].copy_from_slice(&cut.pixels);
    Icon { width: 16, height: 16, pixels }
}

/// The notification area: the arrow (closed or open, normal, under the pointer, held), the icons,
/// the white clock.
fn paint_tray(fb: &mut Framebuffer, layout: &BarLayout, bar: &Bar) {
    if layout.well.w == 0 {
        return;
    }
    if let (Some(open), Some(r)) = (bar.xp_arrow, layout.tray_arrow) {
        let hot = bar.pointer == Some(PointerPart::TrayArrow);
        let state = if hot && bar.pointer_down { 2 } else { i32::from(hot) };
        let pic = icon_of(if open { ARROW_OPEN_PIC.bytes() } else { ARROW_PIC.bytes() }, ARROW_W);
        lay(fb, &pic, state * ARROW_H, ARROW_H, r.x, r.y, true);
    }
    for (icon, r) in bar.tray.iter().zip(&layout.tray) {
        if let Some(icon) = icon {
            fb.draw_icon(icon, r.x, r.y);
        }
    }
    if !bar.clock.is_empty() {
        let font = letters();
        let x = layout.well.right() - CLOCK_RIGHT - font.measure(&bar.clock);
        font.draw(fb, x, text_y(font), &bar.clock, WHITE);
    }
}

/// The bar above size 1 is its 1x picture enlarged whole (2026-12-09, version 1): no picture is
/// drawn at the final size.
pub fn live_icon_boxes(_fonts: &Fonts, _width: i32, _bar: &Bar) -> Vec<(LiveIcon, Rect)> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::Task;

    fn fonts_and<R>(f: impl FnOnce(&Fonts) -> R) -> R {
        let regular = Font::parse(include_str!("../tests/fixtures/tahoma-11px.font")).unwrap();
        let bold = Font::parse(include_str!("../tests/fixtures/tahoma-11px-bold.font")).unwrap();
        f(&Fonts { regular: &regular, bold: &bold })
    }

    fn bar(tasks: usize, icons: usize) -> Bar {
        let task = Task { title: "Window".into(), icon: None, state: TaskState::Normal };
        Bar { tasks: vec![task; tasks], tray: vec![None; icons], clock: "10:03 AM".into(), clock_widest: "12:00 AM".into(), ..Bar::default() }
    }

    fn with_quick(mut b: Bar, icons: usize) -> Bar {
        b.quick_launch = Some(Band { icons: vec![None; icons], ..Band::default() });
        b
    }

    /// The Reference PC at 800x600 with Quick Launch's two icons: three buttons from 160, 151 apart;
    /// five share the room to the hide arrow (94 apart); thirteen page with the arrows at 614.
    #[test]
    fn the_bar_is_laid_out_as_the_reference_pc() {
        fonts_and(|fonts| {
            let l = bar_layout(fonts, 800, &with_quick(bar(3, 3), 2));
            assert_eq!(l.tasks.iter().map(|r| (r.x, r.w)).collect::<Vec<_>>(), [(160, 151), (311, 151), (462, 151)]);
            let q = l.quick.as_ref().unwrap();
            assert_eq!(q.buttons, [Rect::new(62, 0, 23, 30), Rect::new(85, 0, 23, 30)]);
            assert!(q.chevron.is_none() && q.rect.right() == 160);
            // With the arrow, two programs' icons and the system's two: the area from 631, its
            // arrow there; five buttons share 471 columns, the last one wider.
            let arrowed = Bar { xp_arrow: Some(false), system_icons: 2, ..with_quick(bar(5, 4), 2) };
            let l = bar_layout(fonts, 800, &arrowed);
            assert_eq!(l.tray_arrow.map(|r| (r.x, r.y)), Some((631, 5)));
            assert_eq!(l.tasks.iter().map(|r| (r.x, r.w)).collect::<Vec<_>>(), [(160, 94), (254, 94), (348, 94), (442, 94), (536, 95)]);
            assert_eq!(l.tray.iter().map(|r| r.x).collect::<Vec<_>>(), [651, 669, 697, 715]);
            let l = bar_layout(fonts, 800, &Bar { xp_arrow: Some(false), system_icons: 2, ..with_quick(bar(4, 4), 2) });
            assert_eq!(l.tasks.iter().map(|r| r.w).collect::<Vec<_>>(), [117, 118, 118, 118]);
            let l = bar_layout(fonts, 800, &Bar { xp_arrow: Some(false), system_icons: 2, ..with_quick(bar(13, 4), 2) });
            let s = l.scroll.expect("pages");
            assert_eq!((s.up.x, s.up.w), (614, 17));
            assert_eq!(l.tasks.len(), 11);
            assert!(l.tasks.iter().all(|r| r.w == 41));
        });
    }

    /// Thirteen icons on Quick Launch: three shown, the chevron 141..157, the rest in its list.
    #[test]
    fn many_quick_launch_icons_get_the_chevron() {
        let q = quick_layout(631, &Shape::all(13));
        assert_eq!(q.buttons.len(), 3);
        assert_eq!(q.chevron, Some(Rect::new(141, 0, 17, 30)));
        assert_eq!(q.hidden, (3..13).collect::<Vec<_>>());
        assert_eq!(q.rect.right(), 160);
    }

    /// The states: a held button shows pressed, in front or not.
    #[test]
    fn the_task_states() {
        assert_eq!((task_state(false, false, false), task_state(false, true, false), task_state(true, false, false), task_state(true, true, false)), (0, 1, 4, 5));
        assert_eq!((task_state(false, true, true), task_state(true, true, true)), (2, 2));
    }
}
