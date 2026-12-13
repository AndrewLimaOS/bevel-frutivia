//! Windows XP's taskbar (Luna, blue), Bevel95's XP bar style (brief 112; since brief 117 from the
//! owner's own XP: Luna's own bitmaps drawn by XP's theme engine, `paint_part`, and cuts from the
//! owner's captures, bevel-art `xp/...`). Laid out into the same `BarLayout` the classic bar fills,
//! so every click, drag and tooltip of the bar works as before.
//!
//! PROVISIONAL and listed in decisions.md ("Windows XP: the taskbar and Start menu"): the flashing
//! button (Luna's own picture, never seen flashing), the width of several buttons sharing the room,
//! the scroll arrows of a full bar (the 2000 look's).

use std::cell::Cell;

use crate::art::{self, Look};
use crate::fb::{Framebuffer, Icon, Rect};
use crate::layout::{self, BarLayout};
use crate::paint::{Bar, LiveIcon, PointerPart, TaskState};
use crate::text::{Font, Fonts};
use crate::theme::{Theme, WINXP};


thread_local! {
    /// How many XP pictures this thread has read (a test proves the classic bar reads none).
    static READ: Cell<usize> = const { Cell::new(0) };
}

/// How many XP pictures this thread has read so far.
pub fn pictures_read() -> usize {
    READ.with(Cell::get)
}

/// An RGBA picture `w` wide as an `Icon`.
fn icon_of(bytes: impl AsRef<[u8]>, w: i32) -> Icon {
    let bytes = bytes.as_ref();
    let pixels: Vec<u32> = bytes.chunks(4).map(|p| u32::from(p[3]) << 24 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])).collect();
    Icon { width: w, height: pixels.len() as i32 / w.max(1), pixels }
}

/// Luna's own pictures from the owner's XP (brief 117; bevel-art `xp/...`).
const TASKBAR_PIC: art::Pic = art::pic_exactly::<{ 50 * 28 * 4 }>("xp/taskbar", Look::WinXp);
const START_PIC: art::Pic = art::pic_exactly::<{ 99 * 99 * 4 }>("xp/start-button", Look::WinXp);
const WORD_PIC: art::Pic = art::pic_exactly::<{ 72 * 90 * 4 }>("xp/start-word", Look::WinXp);
const SHADOW_PIC: art::Pic = art::pic_exactly::<{ 391 * 5 * 4 }>("xp/start-menu-shadow", Look::WinXp);
const TASK_PIC: art::Pic = art::pic_exactly::<{ 26 * 168 * 4 }>("xp/task-button", Look::WinXp);
const FLASH_PIC: art::Pic = art::pic_exactly::<{ 26 * 28 * 4 }>("xp/task-flash", Look::WinXp);
const TRAY_PIC: art::Pic = art::pic_exactly::<{ 110 * 28 * 4 }>("xp/tray", Look::WinXp);
/// The round arrow (GitHub issue 13): closed (pointing left) then open, 3 states of 20 each.
const CHEVRON_PIC: art::Pic = art::pic_exactly::<{ 19 * 120 * 4 }>("xp/tray-chevron", Look::WinXp);

/// A Luna picture by its bytes and width (counted, as `picture`).
fn luna(bytes: art::Pic, w: i32) -> Icon {
    READ.with(|r| r.set(r.get() + 1));
    icon_of(bytes, w)
}

/// The source column (or row) that column `d` of a part `dn` wide takes from a picture `sn` wide,
/// its first `a` and last `b` kept and the rest stretched or tiled, as XP's theme engine does it
/// (brief 117; `private/probes/xp-pc/render.ps1`, found on the owner's XP): nearest, sampled at
/// `(d·sn + min(sn, dn)/2) / dn` inside the middle; tiled, `d mod sn`.
pub fn theme_index(d: i32, dn: i32, sn: i32, a: i32, b: i32, tile: bool) -> i32 {
    if d < a {
        return d.min(sn - 1);
    }
    if d >= dn - b {
        return (sn - (dn - d)).max(0);
    }
    let (d, dn, sn) = (d - a, dn - a - b, sn - a - b);
    if sn <= 0 || dn <= 0 {
        return a.min(sn + a - 1).max(0);
    }
    let s = if tile { d % sn } else { ((d * sn + sn.min(dn) / 2) / dn).min(sn - 1) };
    a + s
}

/// `theme_index` for rows: the middle sampled at `d·sn / dn` (the owner's XP: the notification
/// area's 4 middle rows over 6 are 12, 12, 13, 14, 14, 15).
pub fn theme_row(d: i32, dn: i32, sn: i32, a: i32, b: i32, tile: bool) -> i32 {
    if tile || d < a || d >= dn - b || sn - a - b <= 0 || dn - a - b <= 0 {
        return theme_index(d, dn, sn, a, b, tile);
    }
    let (sm, dm) = (sn - a - b, dn - a - b);
    a + (((d - a) * sm + (sm - 1) / 2) / dm).min(sm - 1)
}

/// Paints state `state` (0-based, of `states` stacked top to bottom) of a Luna picture over `r`,
/// with the theme's sizing margins (left, right, top, bottom) kept and the rest stretched or tiled
/// (`theme_index`): XP's theme engine, the one rule every Luna part is drawn by. The picture's
/// see-through colour is alpha 0 (made so when it was cut); other alpha is premultiplied rounded
/// and laid as Windows' AlphaBlend does.
pub fn paint_part(fb: &mut Framebuffer, pic: &Icon, states: i32, state: i32, margins: (i32, i32, i32, i32), r: Rect, tile: bool) {
    let sh = pic.height / states.max(1);
    let (l, rt, t, b) = margins;
    for y in 0..r.h {
        let sy = state * sh + theme_row(y, r.h, sh, t, b, tile);
        for x in 0..r.w {
            let sx = theme_index(x, r.w, pic.width, l, rt, tile);
            blend(fb, r.x + x, r.y + y, pic.pixels[(sy * pic.width + sx) as usize]);
        }
    }
}

/// One pixel of straight alpha over the framebuffer: premultiplied (rounded), then laid over
/// (`dst·(255 − a)/255 + src`, rounded), as uxtheme and AlphaBlend do.
fn blend(fb: &mut Framebuffer, x: i32, y: i32, p: u32) {
    let a = p >> 24;
    if a == 0 || x < 0 || y < 0 || x >= fb.width || y >= fb.height {
        return;
    }
    if a == 255 {
        fb.set(x, y, p);
        return;
    }
    let pm = |s: u32| ((p >> s) & 255) * a / 255;
    fb.over_premultiplied(x, y, (a << 24) | (pm(16) << 16) | (pm(8) << 8) | pm(0));
}

/// The Start button: x 0 to 97, the bar's whole height (its picture is 100 wide with two columns
/// of the bar behind it).
pub const START_W: i32 = 98;
/// The notification area: the icons from 11 in, 18 apart, 7 down; the clock's part after them,
/// as wide as the widest time plus `CLOCK_EXTRA` (one icon and "12:00 AM": 93, the survey's).
pub const TRAY_ICON_X: i32 = 11;
pub const TRAY_ICON_Y: i32 = 7;
pub const TRAY_STEP: i32 = 18;
pub const CLOCK_EXTRA: i32 = 18;
/// TaskbarTray's see-through columns before the area's dark line.
const TRAY_LEFT: i32 = 9;
/// The labels' and the clock's baseline (bar rows; the survey: the clock's digits on rows 11-18).
pub const BASELINE: i32 = 19;
/// A task button's icon 10 in and 4 down, its label 30 in (the survey's).
const TASK_ICON_X: i32 = 10;
const TASK_ICON_Y: i32 = 4;
const TASK_LABEL_X: i32 = 30;
/// Room kept right of a label (PROVISIONAL: no screenshot shows a cut label's end exactly).
const TASK_LABEL_RIGHT: i32 = 6;

/// XP's round arrow (GitHub issue 13): Luna's TrayNotifyHoriz::Button, 19x20 (TrueSize), laid over
/// the background's own left edge (its see-through first 9 columns, so 9 left of the area's dark
/// line), 5 rows down; the area keeps its width and the icons their places (measured on the owner's
/// XP: `winxp-truecolor-tray-arrow-collapsed` and `-open`, the dark line at 707 and 689 as without
/// the arrow, the arrow from 698 and 680).
pub const CHEVRON_X: i32 = -TRAY_LEFT;
pub const CHEVRON_Y: i32 = 5;
pub const CHEVRON_W: i32 = 19;
pub const CHEVRON_H: i32 = 20;

/// The notification area for `icons` icons and the clock (`layout::TrayWell`): right-aligned,
/// the bar's whole height; with XP's round arrow (`arrow`) at its left, the icons after it. Also
/// the arrow's place.
fn tray(fonts: &Fonts, width: i32, icons: usize, number: Option<usize>, clock: &str, widest: &str, arrow: bool) -> (layout::TrayWell, Option<Rect>) {
    let h = WINXP.bar.height;
    if clock.is_empty() && icons == 0 && !arrow {
        let empty = Rect::new(width, 0, 0, h);
        return (layout::TrayWell { well: empty, tray: Vec::new(), clock: empty, number: None }, None);
    }
    let number = number.filter(|&k| k < icons);
    let number_w = number.map_or(0, |_| layout::number_part_width(fonts));
    // Without a clock, 6 after the icons (PROVISIONAL: not seen).
    let clock_w = if clock.is_empty() { 6 } else { fonts.regular.measure(widest).max(fonts.regular.measure(clock)) + CLOCK_EXTRA };
    let first = TRAY_ICON_X;
    let w = first + icons as i32 * TRAY_STEP + number_w + clock_w;
    let x = width - w;
    let after_number = |i: usize| if number.is_some_and(|k| i > k) { number_w } else { 0 };
    let tray = (0..icons).map(|i| Rect::new(x + first + i as i32 * TRAY_STEP + after_number(i), TRAY_ICON_Y, 16, 16)).collect();
    let number = number.map(|k| (k, Rect::new(x + first + (k as i32 + 1) * TRAY_STEP, 1, number_w, h - 2)));
    let clock = Rect::new(x + first + icons as i32 * TRAY_STEP + number_w, 1, clock_w, h - 2);
    let arrow = arrow.then(|| Rect::new(x + CHEVRON_X, CHEVRON_Y, CHEVRON_W, CHEVRON_H));
    (layout::TrayWell { well: Rect::new(x, 0, w, h), tray, clock, number }, arrow)
}

/// Where everything of `bar` goes on an XP bar `width` wide; Quick Launch (`Bar::quick_launch`,
/// off as XP shipped, switched on from Toolbars) right of the Start button, the task buttons after
/// it (`xp_quick::layout`).
pub fn bar_layout(theme: &Theme, fonts: &Fonts, width: i32, bar: &Bar) -> BarLayout {
    let _layout = crate::perf::layout_pass();
    let number = bar.tray_number.as_ref().filter(|(_, text)| !text.is_empty()).map(|&(i, _)| i);
    let start = Rect::new(0, 0, START_W, theme.bar.height);
    let (w, arrow) = tray(fonts, width, bar.tray.len(), number, &bar.clock, &bar.clock_widest, bar.xp_arrow.is_some());
    let tasks_right = w.well.x - theme.tray.margin_x;
    let quick = bar.quick_launch.as_ref().map(|q| crate::xp_quick::layout(start, tasks_right, &q.shape(), &theme.task, theme.bar.height));
    let (tasks, first_task, scroll) = match &quick {
        Some(band) => layout::task_buttons_in(theme, band.rect.right(), band.tasks_right, bar.tasks.len(), bar.row),
        None => layout::task_buttons(theme, start, w.well, bar.tasks.len(), bar.row),
    };
    BarLayout {
        start,
        tasks,
        first_task,
        scroll,
        well: w.well,
        tray: w.tray,
        clock: w.clock,
        number: w.number,
        quick,
        task_band: None,
        pinned: Vec::new(),
        show_desktop: None,
        tray_arrow: arrow,
        task_pages: Vec::new(),
        language: None,
        aero: false,
    }
}

/// Paints the XP bar (the framebuffer 30 tall) and returns where everything went.
pub fn paint_bar(fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, bar: &Bar) -> BarLayout {
    let layout = bar_layout(theme, fonts, fb.width, bar);
    let h = theme.bar.height;
    // The band: TaskbarBackground tiled, its rows 15 and 16 repeated to the height.
    crate::xp4::paint_part_as(crate::xp4::Master::Taskbar, fb, &luna(TASKBAR_PIC, 50), 1, 0, (0, 0, 15, 11), Rect::new(0, 0, fb.width, h), true);
    // The Start button: StartButton's state (normal, under the pointer, pressed: also while the
    // menu is open), 99 wide and 32 tall from the bar's top (its last 2 rows below the bar), the
    // flag and the word as Windows drew them on that state (cut from the owner's captures).
    let start = match (bar.start_pressed, bar.pointer == Some(PointerPart::Start), bar.pointer_down) {
        (true, ..) | (false, true, true) => 2,
        (false, true, false) => 1,
        _ => 0,
    };
    crate::xp4::paint_part_as(crate::xp4::Master::StartButton, fb, &luna(START_PIC, 99), 3, start, (6, 52, 13, 14), Rect::new(0, 0, 99, 32), false);
    crate::xp4::paint_part_as(crate::xp4::Master::StartWord, fb, &luna(WORD_PIC, 72), 3, start, (0, 0, 0, 0), Rect::new(8, 0, 72, 30), false);
    if let (Some(band), Some(q)) = (&layout.quick, &bar.quick_launch) {
        // (a picture the caller draws at the final size is left out, as the task buttons')
        crate::xp_quick::paint(fb, band, q, |i| bar.drawn_later.contains(&LiveIcon::Quick(i)));
    }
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
        // A picture the caller draws at the final size is left out (`Bar::drawn_later`).
        let index = layout.first_task + i;
        let later = bar.drawn_later.contains(&LiveIcon::Task(index));
        let hot = bar.pointer == Some(PointerPart::Task(index));
        paint_task(fb, fonts, r, task, later, hot, hot && bar.pointer_down, h);
    }
    if let Some(s) = layout.scroll {
        crate::paint::paint_scroll_arrows(fb, theme, s, bar.scroll_pressed);
    }
    paint_tray(fb, theme, fonts, &layout, bar);
    // Pressed, the Start menu is open (Windows opens it at the press): its drop shadow lies over the
    // bar's top 5 rows under it, as in every capture of the owner's (the fault of 2026-11-26: the
    // flag's cut held it, so a band of it stood over the word alone).
    if start == 2 {
        let mut shadow = luna(SHADOW_PIC, 391);
        let word = luna(WORD_PIC, 72);
        for y in 0..shadow.height {
            for x in 8..80 {
                // (the flag's and the word's cut pixels hold it already: cut under the open menu)
                if word.pixels[((2 * 30 + y) * 72 + x - 8) as usize] >> 24 != 0 {
                    shadow.pixels[(y * shadow.width + x) as usize] = 0;
                }
            }
        }
        // (black, so straight and premultiplied are one; recorded for the upscaled way, which lays
        // the whole shadow at the size over the masters' button and word: brief 121)
        let r = Rect::new(0, 0, shadow.width, shadow.height.min(h));
        crate::xp4::paint_part_as(crate::xp4::Master::MenuShadow, fb, &shadow, 1, 0, (0, 0, 0, 0), r, false);
    }
    layout
}

/// The 1x boxes of the task buttons' program pictures (16×16 at 10, 4 in each button shown with a
/// picture, one pixel right and down on a pushed-in button as `paint_task` draws it; a dragged
/// button where it is drawn).
pub fn live_icon_boxes(theme: &Theme, fonts: &Fonts, width: i32, bar: &Bar) -> Vec<(LiveIcon, Rect)> {
    let layout = bar_layout(theme, fonts, width, bar);
    let quick = match (&layout.quick, &bar.quick_launch) {
        (Some(band), Some(q)) => crate::xp_quick::icon_boxes(band, q),
        _ => Vec::new(),
    };
    let quick = quick.into_iter().map(|(i, r)| (LiveIcon::Quick(i), r));
    bar.tasks
        .iter()
        .skip(layout.first_task)
        .zip(&layout.tasks)
        .enumerate()
        .filter(|(_, (task, _))| task.icon.is_some())
        .map(|(i, (task, &r))| {
            let x = bar.task_x.get(i).copied().unwrap_or(r.x);
            let index = layout.first_task + i;
            let hot = bar.pointer == Some(PointerPart::Task(index));
            let d = content_shift(task_look(task, hot, hot && bar.pointer_down));
            (LiveIcon::Task(index), Rect::new(x + TASK_ICON_X + d, r.y + TASK_ICON_Y + d, 16, 16))
        })
        .chain(quick)
        .collect()
}

/// The task button's state in TaskBandButton (0-based: normal, under the pointer, pressed, -,
/// in front, in front under the pointer); a button held down shows pressed, in front or not.
pub fn task_state(front: bool, hot: bool, pressed: bool) -> i32 {
    match (front, hot, pressed) {
        (_, _, true) => 2,
        (true, true, false) => 5,
        (true, false, false) => 4,
        (false, true, false) => 1,
        (false, false, false) => 0,
    }
}

/// What a task button shows: `None` the flashing picture (TaskBandFlashButton), else its
/// TaskBandButton state (`task_state`).
fn task_look(task: &crate::paint::Task, hot: bool, pressed: bool) -> Option<i32> {
    if task.state == TaskState::Flashing && !hot && !pressed {
        None
    } else {
        Some(task_state(task.state != TaskState::Normal, hot, pressed))
    }
}

/// How far a task button's picture and label move right and down in its look (2026-12-08,
/// measured on the XP Reference PC, `xp_task_content_moves_as_on_the_reference_pc`): one pixel
/// in the pressed, in front and in front under the pointer states (2, 4, 5), as XP draws a pushed
/// button's content; none in the normal and under the pointer states. On the flashing picture
/// none (PROVISIONAL: XP's flashing was never captured).
fn content_shift(look: Option<i32>) -> i32 {
    i32::from(matches!(look, Some(2 | 4 | 5)))
}

/// A task button over the bar's whole height `h` (TaskBandButton, margins 17, 5, 15, 8: found
/// exact on the owner's XP): plain, under the pointer, held, in front, in front under the pointer;
/// a flashing one in the half of its flashing that shows, TaskBandFlashButton (margins 4:
/// PROVISIONAL, never seen flashing); the icon and the white label.
#[allow(clippy::too_many_arguments)]
fn paint_task(fb: &mut Framebuffer, fonts: &Fonts, r: Rect, task: &crate::paint::Task, icon_later: bool, hot: bool, pressed: bool, h: i32) {
    let whole = Rect::new(r.x, 0, r.w, h);
    let look = task_look(task, hot, pressed);
    match look {
        None => crate::xp4::paint_part_as(crate::xp4::Master::TaskFlash, fb, &luna(FLASH_PIC, 26), 1, 0, (4, 4, 4, 4), whole, false),
        Some(state) => crate::xp4::paint_part_as(crate::xp4::Master::TaskButton, fb, &luna(TASK_PIC, 26), 6, state, (17, 5, 15, 8), whole, false),
    }
    // Pushed in (held, in front): the picture and the label one pixel right and down; the label's
    // room moves with it (PROVISIONAL: no capture shows a cut label's end on a pushed button).
    let d = content_shift(look);
    let x = match &task.icon {
        Some(icon) => {
            if !icon_later {
                fb.draw_icon(icon, r.x + TASK_ICON_X + d, r.y + TASK_ICON_Y + d);
            }
            r.x + TASK_LABEL_X + d
        }
        None => r.x + TASK_ICON_X + d,
    };
    let font = fonts.regular;
    let text = font.elide(&task.title, r.right() - TASK_LABEL_RIGHT + d - x);
    label(fb, font, x, d, &text);
}

fn label(fb: &mut Framebuffer, font: &Font, x: i32, dy: i32, text: &str) {
    font.draw(fb, x, BASELINE + dy - font.ascent, text, crate::theme::rgb(0xFFFFFF));
}

/// The notification area: its picture (23 left, the stretched fill, 20 right), the icons, the
/// white clock.
fn paint_tray(fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, layout: &BarLayout, bar: &Bar) {
    if layout.well.w == 0 {
        return;
    }
    // TaskbarTray (margins 34, 10, 12, 12; red see-through): its first 9 columns see-through, so
    // it is laid from 9 columns left of the area's dark line (found on the owner's XP: exact).
    let r = Rect::new(layout.well.x - TRAY_LEFT, 0, layout.well.w + TRAY_LEFT, theme.bar.height);
    crate::xp4::paint_part_as(crate::xp4::Master::Tray, fb, &luna(TRAY_PIC, 110), 1, 0, (34, 10, 12, 12), r, false);
    // XP's round arrow (GitHub issue 13): closed or open, normal, under the pointer or held.
    if let (Some(open), Some(r)) = (bar.xp_arrow, layout.tray_arrow) {
        let hot = bar.pointer == Some(PointerPart::TrayArrow);
        let state = if hot && bar.pointer_down { 2 } else { i32::from(hot) };
        // (TrueSize: no margins; above size 1 upscaled, from its master for that state)
        crate::xp4::paint_part_as(crate::xp4::Master::TrayChevron, fb, &luna(CHEVRON_PIC, CHEVRON_W), 6, if open { 3 + state } else { state }, (0, 0, 0, 0), r, false);
    }
    for (icon, r) in bar.tray.iter().zip(&layout.tray) {
        if let Some(icon) = icon {
            fb.draw_icon(icon, r.x, r.y);
        }
    }
    if !bar.clock.is_empty() {
        let x = layout::clock_text_x(fonts, layout.clock, &bar.clock);
        fonts.regular.draw(fb, x, BASELINE - fonts.regular.ascent, &bar.clock, theme.colors.clock_text);
    }
    if let (Some((_, part)), Some((_, text))) = (layout.number, &bar.tray_number) {
        fonts.regular.draw(fb, part.x + layout::NUMBER_PAD, BASELINE - fonts.regular.ascent, text, theme.colors.clock_text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// XP's theme engine (brief 117): the margins as they are, the middle stretched nearest with
    /// centre sampling or tiled; a part as wide as the picture is the picture.
    #[test]
    fn the_theme_engine_keeps_the_margins_and_stretches_the_middle() {
        // A task button: 26 wide, margins 17 and 5: the middle 4 columns over 138 at 160.
        let col = |x| theme_index(x, 160, 26, 17, 5, false);
        assert_eq!((0..17).map(col).collect::<Vec<_>>(), (0..17).collect::<Vec<_>>());
        assert_eq!((155..160).map(col).collect::<Vec<_>>(), vec![21, 22, 23, 24, 25]);
        let mid: Vec<i32> = (17..155).map(col).collect();
        assert!(mid.windows(2).all(|w| w[0] <= w[1]) && mid.iter().all(|s| (17..21).contains(s)), "in order, inside");
        // (d·4 + 2) / 138: the first source column for d 0..=33 (34 columns).
        assert_eq!(mid.iter().filter(|&&s| s == 17).count(), 34);
        // As wide as the picture: the picture.
        assert_eq!((0..26).map(|x| theme_index(x, 26, 26, 17, 5, false)).collect::<Vec<_>>(), (0..26).collect::<Vec<_>>());
        // Tiled: the band's 50 columns again and again; its rows 15 and 16 repeated to 30.
        assert_eq!(theme_index(123, 800, 50, 0, 0, true), 23);
        let rows: Vec<i32> = (0..30).map(|y| theme_index(y, 30, 28, 15, 11, true)).collect();
        assert_eq!(&rows[13..20], &[13, 14, 15, 16, 15, 16, 17]);
        assert_eq!(rows[29], 27);
        // The states: a held button shows pressed, in front or not.
        assert_eq!((task_state(false, false, false), task_state(false, true, false), task_state(true, false, false), task_state(true, true, false)), (0, 1, 4, 5));
        assert_eq!((task_state(false, true, true), task_state(true, true, true)), (2, 2));
    }

    fn fonts_and<R>(f: impl FnOnce(&Fonts) -> R) -> R {
        let regular = Font::parse(include_str!("../tests/fixtures/tahoma-11px.font")).unwrap();
        let bold = Font::parse(include_str!("../tests/fixtures/tahoma-11px-bold.font")).unwrap();
        f(&Fonts { regular: &regular, bold: &bold })
    }

    fn bar(tasks: usize, icons: usize) -> Bar {
        let task = crate::paint::Task { title: "Window".into(), icon: None, state: TaskState::Normal };
        Bar { tasks: vec![task; tasks], tray: vec![None; icons], clock: "10:58 AM".into(), clock_widest: "12:00 AM".into(), ..Bar::default() }
    }

    /// XP's round arrow (GitHub issue 13): only while an icon is hidden; it lies over the area's
    /// left edge (the owner's XP: from 698 with the dark line at 707), the area, the icons and the
    /// clock keep their places.
    #[test]
    fn the_round_arrow_stands_left_of_the_icons_only_when_asked() {
        fonts_and(|fonts| {
            let plain = bar_layout(&WINXP, fonts, 800, &bar(1, 1));
            assert_eq!(plain.tray_arrow, None);
            let with = bar_layout(&WINXP, fonts, 800, &Bar { xp_arrow: Some(false), ..bar(1, 1) });
            assert_eq!(with.well, plain.well);
            assert_eq!(with.well.x, 707, "one icon, as the capture");
            assert_eq!(with.tray_arrow, Some(Rect::new(698, 5, 19, 20)));
            assert_eq!((&with.tray, with.clock), (&plain.tray, plain.clock));
            assert!(with.tray_arrow.unwrap().right() <= with.tray[0].x);
            // Nothing but the arrow (every icon hidden, no clock): the area is there for it.
            let alone = bar_layout(&WINXP, fonts, 800, &Bar { xp_arrow: Some(false), clock: String::new(), ..bar(0, 0) });
            assert!(alone.tray_arrow.is_some() && alone.well.w > 0);
        });
    }

    /// The bar's layout as the survey measured it at 800×600, and at other widths and counts:
    /// the Start button 98 wide; buttons from 106, 160 wide while there is room, no gap; four of
    /// them 147 (desktop-full); the notification area 93 wide with one icon, 18 more per icon.
    #[test]
    fn the_bar_is_laid_out_as_the_screenshots() {
        fonts_and(|fonts| {
            let l = bar_layout(&WINXP, fonts, 800, &bar(3, 1));
            assert_eq!(l.start, Rect::new(0, 0, 98, 30));
            assert_eq!(l.tasks, vec![Rect::new(106, 3, 160, 25), Rect::new(266, 3, 160, 25), Rect::new(426, 3, 160, 25)]);
            assert_eq!(l.well, Rect::new(707, 0, 93, 30));
            assert_eq!(l.tray, vec![Rect::new(718, 7, 16, 16)]);
            let l = bar_layout(&WINXP, fonts, 800, &bar(4, 1));
            assert_eq!(l.tasks.iter().map(|r| (r.x, r.w)).collect::<Vec<_>>(), [(106, 147), (253, 147), (400, 147), (547, 147)]);
            let l = bar_layout(&WINXP, fonts, 800, &bar(0, 2));
            assert_eq!(l.well, Rect::new(689, 0, 111, 30), "two icons: 111 (the survey's 16-bit shot)");
            // Wider screens: still 160 at most; many buttons share the room, then the arrows.
            let l = bar_layout(&WINXP, fonts, 1920, &bar(5, 1));
            assert!(l.tasks.iter().all(|r| r.w == 160) && l.scroll.is_none());
            let l = bar_layout(&WINXP, fonts, 800, &bar(40, 1));
            assert!(l.scroll.is_some() && l.tasks.iter().all(|r| r.right() <= l.well.x));
            assert!(l.quick.is_none() && l.task_band.is_none());
        });
    }

    /// A classic bar never reads an XP picture; the XP bar does.
    #[test]
    fn a_classic_bar_asks_no_xp_picture() {
        fonts_and(|fonts| {
            let before = pictures_read();
            for theme in [&crate::theme::WIN95, &crate::theme::WIN98, &crate::theme::WIN2000] {
                let mut fb = Framebuffer::new(640, theme.bar.height, 0);
                crate::paint::paint_bar(&mut fb, theme, fonts, &bar(3, 1));
            }
            assert_eq!(pictures_read(), before, "no XP picture for a classic bar");
            let mut fb = Framebuffer::new(800, 30, 0);
            crate::paint::paint_bar(&mut fb, &WINXP, fonts, &bar(3, 1));
            assert!(pictures_read() > before);
        });
    }

    /// settings.txt's `bar_style`: classic unless it says xp; a word it does not know is warned
    /// about and leaves the default.
    #[test]
    fn the_style_is_read_from_the_settings() {
        use crate::theme::BarStyle;
        assert_eq!(crate::config::parse("").0.bar_style, BarStyle::Classic);
        assert_eq!(crate::config::parse("bar_style = xp\n").0.bar_style, BarStyle::Xp);
        assert_eq!(crate::config::parse("bar_style = classic\n").0.bar_style, BarStyle::Classic);
        let (c, warnings) = crate::config::parse("bar_style = 8\n");
        assert_eq!(c.bar_style, BarStyle::Classic);
        assert!(!warnings.is_empty());
        assert_eq!(BarStyle::from_setting(BarStyle::Xp.setting()), Some(BarStyle::Xp));
        assert_eq!(crate::theme::bar_theme(crate::theme::Era::Win95, crate::theme::Depth::Sixteen, BarStyle::Xp).slug, "winxp");
        assert_eq!(crate::theme::bar_theme(crate::theme::Era::Win95, crate::theme::Depth::Sixteen, BarStyle::Classic).slug, "win95");
    }

    /// The way back after a failure (the review of brief 112): with the mark, a style other than
    /// the classic one starts classic for the run and says so; without it, as asked; a mark under
    /// the classic style says nothing.
    #[test]
    fn a_failed_style_starts_classic_until_a_look_is_chosen() {
        use crate::theme::{BarStyle, Era, look_chosen, style_after_failure};
        assert_eq!(style_after_failure(BarStyle::Xp, true, false), (BarStyle::Classic, true));
        assert_eq!(style_after_failure(BarStyle::Seven, true, false), (BarStyle::Classic, true));
        assert_eq!(style_after_failure(BarStyle::Xp, false, false), (BarStyle::Xp, false));
        assert_eq!(style_after_failure(BarStyle::Classic, true, false), (BarStyle::Classic, false));
        assert_eq!(style_after_failure(BarStyle::Classic, false, false), (BarStyle::Classic, false));
        // A first start (the welcome's, no settings.txt) after a style failed during the welcome: told
        // too (the review of 2026-12-05, W6); without a mark nothing is said.
        assert_eq!(style_after_failure(BarStyle::Classic, true, true), (BarStyle::Classic, true));
        assert_eq!(style_after_failure(BarStyle::Classic, false, true), (BarStyle::Classic, false));
        // The review of brief 114, finding 5: in the run after a failure (classic 98 shown,
        // settings.txt still says XP), choosing the classic look shown changes nothing on screen
        // and writes `bar_style = classic`; choosing XP again switches and writes nothing (the
        // file says XP already); another classic look switches and writes.
        let fallback = ((Era::Win98, BarStyle::Classic), BarStyle::Xp);
        assert_eq!(look_chosen(fallback.0, fallback.1, (Era::Win98, BarStyle::Classic)), (false, true));
        assert_eq!(look_chosen(fallback.0, fallback.1, (Era::Win98, BarStyle::Xp)), (true, false));
        assert_eq!(look_chosen(fallback.0, fallback.1, (Era::Win2000, BarStyle::Classic)), (true, true));
        assert_eq!(look_chosen(fallback.0, BarStyle::Seven, (Era::Win98, BarStyle::Seven)), (true, false));
        // An ordinary run: the look shown chosen again does nothing; XP runs over 2000.
        let xp = ((Era::Win2000, BarStyle::Xp), BarStyle::Xp);
        assert_eq!(look_chosen(xp.0, xp.1, (Era::Win95, BarStyle::Xp)), (false, false));
        assert_eq!(look_chosen(xp.0, xp.1, (Era::Win2000, BarStyle::Seven)), (true, true));
        assert_eq!(look_chosen((Era::Win95, BarStyle::Classic), BarStyle::Classic, (Era::Win95, BarStyle::Classic)), (false, false));
    }

    /// Luna's pictures as cut: the band opaque, the button's and the tray's see-through colour
    /// alpha 0 (the button's right end, the tray's first columns).
    #[test]
    fn lunas_pictures_keep_their_see_through_parts() {
        let band = icon_of(TASKBAR_PIC, 50);
        assert!(band.pixels.iter().all(|p| p >> 24 == 255));
        let tray = icon_of(TRAY_PIC, 110);
        assert!((0..28).all(|y| tray.pixels[(y * 110) as usize] >> 24 == 0), "the tray's first column see-through");
        let task = icon_of(TASK_PIC, 26);
        assert!(task.pixels.iter().any(|p| p >> 24 == 0) && task.pixels.iter().any(|p| p >> 24 == 255));
        assert_eq!(icon_of(WORD_PIC, 72).height, 90);
    }
}
