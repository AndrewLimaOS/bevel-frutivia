//! The Aero skin of the control kit (Windows 7's controls in Bevel95's property sheets, 2026-12-09):
//! under the 7 style Bevel95 Settings and Taskbar Properties draw their controls as Windows 7's
//! aero.msstyles drew them. The shared control painters (`dialog::push_button`, `drop_down`,
//! `properties::check_box`, `group_box`, `tab`, `page_frame`, the option buttons) ask the theme's
//! colours (`Colors::aero`, only `theme::WIN7_DIALOGS`) and hand over to this table, as they do to
//! `luna_controls` under the XP style; every other look's path is untouched.
//!
//! The table: one row per part, aero.msstyles' own 96-DPI picture (`seven/aero-*` in bevel-art),
//! its states one under the other and its sizing margins (left, right, top, bottom), drawn by the
//! theme rule every themed part is drawn by (`xp::paint_part`). The pictures and numbers are the
//! theme's: Button parts 1 (push button: 6 states, margins 6, 6, 5, 5, its disabled text 838383),
//! 2 (radio button, 8), 3 (check box, 20; their disabled text 6D6D6D) and 4 (group box: 2, 2, 2,
//! 3, tiled, its middle see-through); ComboBox part 5 (read-only drop-down list: 4 states, 3, 3, 4,
//! 4); Tab part 1 (5 states, 2, 2, 13, 4). Drawn by hand, being plain lines: the drop-down glyph
//! (part 6's 96-DPI picture: a 7 x 4 arrow, black, AFAFAF disabled), the first tab's one pixel
//! that part 2 keeps (the pane's left line under the tab in front), the pane (part 9: an 898C95
//! line) and the body (part 10: white). Above size 1 they are enlarged with the window (shortcut:
//! no 120- to 192-DPI pictures, as Windows 7 had for the boxes and the glyph; take them from the
//! theme when the sheets get native sizes). Hot states come from the pointer the host follows
//! (`luna_controls::with_hot`).

use crate::art::CAPTION_ADVANCES;

use crate::art::Look;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::luna_controls::{State, is_hot, state_of};
use crate::text::Font;

/// Text on the controls, and grayed text: the push button's (838383) and the boxes' (6D6D6D).
pub const TEXT: u32 = 0xFF00_0000;
pub const BUTTON_DISABLED_TEXT: u32 = 0xFF83_8383;
pub const DISABLED_TEXT: u32 = 0xFF6D_6D6D;
/// The page inside the tab control (Tab part 10's one pixel) and the pane's line (part 9).
pub const BODY: u32 = 0xFFFF_FFFF;
pub const PANE_LINE: u32 = 0xFF89_8C95;
/// The drop-down glyph's arrow, grayed.
pub const GLYPH_DISABLED: u32 = 0xFFAF_AFAF;

/// One part: its picture, how many states it holds, its sizing margins and whether its middle is
/// tiled (else stretched).
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub name: &'static str,
    bytes: crate::art::Pic,
    pub width: i32,
    pub states: i32,
    pub margins: (i32, i32, i32, i32),
    pub tile: bool,
    /// aero.msstyles' own pictures hold their colours premultiplied (measured: the drop-down
    /// list's half-seen corners over white); the DWM atlas's are straight.
    pub premultiplied: bool,
}

impl Row {
    pub fn picture(&self) -> Icon {
        let mut icon = crate::luna::icon_of(self.bytes, self.width);
        if self.premultiplied {
            // The straight colour whose premultiplying (`xp::paint_part`, rounding down) gives
            // back the stored one exactly.
            for p in &mut icon.pixels {
                let a = *p >> 24;
                if a > 0 && a < 255 {
                    let up = |s: u32| ((((*p >> s) & 255) * 255).div_ceil(a)).min(255) << s;
                    *p = a << 24 | up(16) | up(8) | up(0);
                }
            }
        }
        icon
    }
}

macro_rules! pic {
    ($name:literal, $w:literal, $h:literal) => {
        crate::art::pic_exactly::<{ $w * $h * 4 }>($name, Look::Win7)
    };
}

pub const PUSH_BUTTON: Row =
    Row { name: "push button", bytes: pic!("seven/aero-push-button", 13, 138), width: 13, states: 6, margins: (6, 6, 5, 5), tile: false, premultiplied: true };
pub const CHECK_BOX: Row =
    Row { name: "check box", bytes: pic!("seven/aero-check-box", 13, 260), width: 13, states: 20, margins: (0, 0, 0, 0), tile: false, premultiplied: true };
pub const RADIO_BUTTON: Row =
    Row { name: "radio button", bytes: pic!("seven/aero-radio-button", 13, 104), width: 13, states: 8, margins: (0, 0, 0, 0), tile: false, premultiplied: true };
pub const GROUP_BOX: Row =
    Row { name: "group box", bytes: pic!("seven/aero-group-box", 5, 6), width: 5, states: 1, margins: (2, 2, 2, 3), tile: true, premultiplied: true };
pub const DROP_LIST: Row =
    Row { name: "drop-down list", bytes: pic!("seven/aero-combo-readonly", 7, 84), width: 7, states: 4, margins: (3, 3, 4, 4), tile: false, premultiplied: true };
const SCROLL_ARROW: Row = Row { name: "scroll arrow", bytes: pic!("seven/aero-scroll-arrow", 17, 340), width: 17, states: 20, margins: (8, 8, 8, 8), tile: false, premultiplied: true };
const SCROLL_GLYPH: Row = Row { name: "scroll glyph", bytes: pic!("seven/aero-scroll-glyph", 13, 260), width: 13, states: 20, margins: (0, 0, 0, 0), tile: false, premultiplied: true };
const SCROLL_THUMB: Row = Row { name: "scroll thumb", bytes: pic!("seven/aero-scroll-thumb", 17, 110), width: 17, states: 5, margins: (8, 8, 5, 5), tile: false, premultiplied: true };
const SCROLL_GRIPPER: Row = Row { name: "scroll gripper", bytes: pic!("seven/aero-scroll-gripper", 9, 50), width: 9, states: 5, margins: (0, 0, 0, 0), tile: false, premultiplied: true };
const SCROLL_TRACK: Row = Row { name: "scroll track", bytes: pic!("seven/aero-scroll-track", 14, 5), width: 14, states: 5, margins: (10, 3, 0, 0), tile: false, premultiplied: true };

/// Windows 7's vertical scroll bar (aero.msstyles' ScrollBar parts, measured on the contributor's VM's Customize
/// Start Menu list: the track, each arrow button with its 13 x 13 glyph two pixels in, the thumb
/// with its gripper in the middle) in `bar` with the thumb at `thumb`, an arrow pressed while held
/// and hot under the pointer. The pictures are 17 wide; in the 16 of Bevel95's bars the middle
/// column is left out (PROVISIONAL: Windows 7's bars are 17 wide).
pub fn scroll_bar(fb: &mut Framebuffer, bar: Rect, thumb: Rect, up_held: bool, down_held: bool) {
    lay(fb, &SCROLL_TRACK, 0, Rect::new(bar.x, bar.y, bar.w, bar.h));
    let state = |r: Rect, held: bool| if held { 2 } else { i32::from(is_hot(r)) };
    let side = bar.w.min(17);
    for (r, base, held) in [(Rect::new(bar.x, bar.y, bar.w, side), 0, up_held), (Rect::new(bar.x, bar.bottom() - side, bar.w, side), 4, down_held)] {
        let s = base + state(r, held);
        lay(fb, &SCROLL_ARROW, s, r);
        lay(fb, &SCROLL_GLYPH, s, Rect::new(r.x + (r.w - 13 + 1) / 2, r.y + 2, 13, 13));
    }
    let s = state(thumb, false);
    lay(fb, &SCROLL_THUMB, s, thumb);
    if thumb.h >= 14 {
        lay(fb, &SCROLL_GRIPPER, s, Rect::new(thumb.x + (thumb.w - 9 + 1) / 2, thumb.y + (thumb.h - 10 + 1) / 2, 9, 10));
    }
}

pub const TAB: Row = Row { name: "tab", bytes: pic!("seven/aero-tab-item", 5, 95), width: 5, states: 5, margins: (2, 2, 13, 4), tile: false, premultiplied: true };

/// Every row of the table.
pub const TABLE: [Row; 6] = [PUSH_BUTTON, CHECK_BOX, RADIO_BUTTON, GROUP_BOX, DROP_LIST, TAB];

/// The push button's room for its focus rectangle (ContentMargins 3).
pub const FOCUS_INSET: i32 = 3;

fn lay(fb: &mut Framebuffer, row: &Row, state: i32, r: Rect) {
    lay_fading(fb, row, state, r, None);
}

/// `lay`, cross-fading from what the part showed when its state changed (`aero_motion`); `pulse`:
/// the state the default button pulses towards.
fn lay_fading(fb: &mut Framebuffer, row: &Row, state: i32, r: Rect, pulse: Option<i32>) {
    let picture = row.picture();
    crate::aero_motion::fade(fb, row.name, state, r, pulse, |fb, s| crate::xp::paint_part(fb, &picture, row.states, s, row.margins, r, row.tile));
}

/// A push button over `r`: its state (the default button's blue rim at rest), the label centred,
/// black or grayed 838383, and the focus dots 3 inside while it has the focus and keys show.
#[allow(clippy::too_many_arguments)]
pub fn push_button(fb: &mut Framebuffer, font: &Font, r: Rect, label: &str, default: bool, pressed: bool, focused: bool, enabled: bool, keys: bool) {
    let state = match state_of(r, pressed, enabled) {
        State::Normal if default => 4,
        s => s as i32,
    };
    // The default button at rest pulses towards its next state (PBS_DEFAULTED_ANIMATING).
    lay_fading(fb, &PUSH_BUTTON, state, r, (state == 4).then_some(5));
    let w = font.measure_label(label);
    let at = (r.x + (r.w - w) / 2, r.y + (r.h - font.height) / 2);
    font.draw_label(fb, at, label, i32::MAX, if enabled { TEXT } else { BUTTON_DISABLED_TEXT }, keys);
    if focused {
        focus(fb, r.inset(FOCUS_INSET, FOCUS_INSET, FOCUS_INSET, FOCUS_INSET));
    }
}

/// The focus rectangle round `r`: DrawFocusRect's dots, every other pixel from the one after its
/// corner, each what was under it XOR F0F0F0 (measured: 0F0F0F on the white page).
pub fn focus(fb: &mut Framebuffer, r: Rect) {
    let mut dot = |x: i32, y: i32| {
        if (x - r.x + y - r.y) % 2 == 1 {
            fb.set(x, y, fb.get(x, y) ^ 0x00F0_F0F0);
        }
    };
    for x in r.x..r.right() {
        dot(x, r.y);
        dot(x, r.bottom() - 1);
    }
    for y in r.y + 1..r.bottom() - 1 {
        dot(r.x, y);
        dot(r.right() - 1, y);
    }
}

/// Runs `f` (a box's painting at `at`) lit as Windows 7 lights a check box or radio button: hot
/// while the pointer is anywhere on the control's `area`, its label too (measured on the contributor's VM;
/// the sheets' boxes, and Connect to a Network's Hide characters too).
pub fn lit_by<R>(area: Option<Rect>, at: (i32, i32), f: impl FnOnce() -> R) -> R {
    match area {
        Some(a) => crate::luna_controls::with_hot(is_hot(a).then_some(at), f),
        None => f(),
    }
}

/// A check box's 13-pixel picture at (x, y): unchecked or checked, each normal, hot, pressed,
/// disabled.
pub fn check_box(fb: &mut Framebuffer, x: i32, y: i32, checked: bool, pressed: bool, enabled: bool) {
    let r = Rect::new(x, y, 13, 13);
    lay(fb, &CHECK_BOX, i32::from(checked) * 4 + state_of(r, pressed, enabled) as i32, r);
}

/// A radio button's 13-pixel picture at (x, y).
pub fn radio_button(fb: &mut Framebuffer, x: i32, y: i32, checked: bool, pressed: bool, enabled: bool) {
    let r = Rect::new(x, y, 13, 13);
    lay(fb, &RADIO_BUTTON, i32::from(checked) * 4 + state_of(r, pressed, enabled) as i32, r);
}

/// A group box over `r` (the classic group box's rectangle): its rounded D5DFE5 line with the white
/// inside it, the caption where the classic one stands, on a gap in the top line that shows what
/// was under it.
pub fn group_box(fb: &mut Framebuffer, font: &Font, r: Rect, label: &str, keys: bool) {
    let text_x = r.x + 9;
    let gap = Rect::new(text_x - 2, r.y, font.measure_label(label) + 4, 2);
    let under: Vec<u32> = (0..gap.h).flat_map(|dy| (0..gap.w).map(move |dx| (gap.x + dx, gap.y + dy))).map(|(x, y)| fb.get(x, y)).collect();
    lay(fb, &GROUP_BOX, 0, r);
    if !label.is_empty() {
        for dy in 0..gap.h {
            for dx in 0..gap.w {
                fb.set(gap.x + dx, gap.y + dy, under[(dy * gap.w + dx) as usize]);
            }
        }
    }
    font.draw_label(fb, (text_x, r.y - 6), label, i32::MAX, TEXT, keys);
}

/// A drop-down list's field over `r`: the read-only box in its state, and the glyph where the
/// theme's 10 x 19 glyph centred in the classic drop button (`button`) puts its arrow. Gives back
/// where the chosen entry's text goes (the classic well's inside, so every caller's text stays).
pub fn drop_list(fb: &mut Framebuffer, r: Rect, button: Rect, pressed: bool, enabled: bool) -> Rect {
    lay(fb, &DROP_LIST, state_of(r, pressed, enabled) as i32, r);
    let (x, y) = (button.x + (button.w - 10) / 2 + 3, r.y + (r.h - 19) / 2 + 8);
    for row in 0..4 {
        fb.hline(x + row, y + row, 7 - 2 * row, if enabled { TEXT } else { GLYPH_DISABLED });
    }
    r.inset(2, 2, 2, 2)
}

/// A tab over `r` (the classic tab's rectangle; the tab in front is given 2 taller and 2 wider
/// each side), one row taller so the tab in front opens into the page: selected in front, else hot
/// under the pointer. The first tab in front keeps the pane's left line under it (Tab part 2).
pub fn tab(fb: &mut Framebuffer, r: Rect, front: bool, first: bool) {
    let state = if front { 2 } else { i32::from(is_hot(r)) };
    lay(fb, &TAB, state, r);
    if front && first {
        fb.set(r.x, r.bottom(), PANE_LINE);
    }
}

/// A property sheet's page over `r` (the classic page frame's rectangle): the pane's 898C95 line
/// and the white body inside and round it.
pub fn page(fb: &mut Framebuffer, r: Rect) {
    fb.fill(r, BODY);
    // Measured: the line stops 2 short of the right and 1 above the bottom, white beyond it.
    fb.frame(Rect::new(r.x, r.y, r.w - 2, r.h - 1), PANE_LINE, PANE_LINE);
}

/// Windows 7's frame round a property sheet: what is behind it. `glass` is the window's glass (its
/// size; Enable transparency cleared, one colour: `seven::glass`), `at` its top-left corner on its
/// screen of `screen` pixels (for the reflection).
#[derive(Clone, Debug, PartialEq)]
pub struct Glass {
    pub glass: Framebuffer,
    pub at: (i32, i32),
    pub screen: (i32, i32),
    /// Windows 7 Basic (Aero off): Basic's opaque frame, the glass only seen in its round corners.
    pub basic: bool,
    /// The window is the one in front (its frame and X lighter, the inactive X's picture, when not).
    pub active: bool,
    /// Which era's Aero frame: Windows 7's, or Vista's (Athrio,
    /// 2026-12-22: Vista's Settings still wore the code-drawn classic
    /// caption and had no Aero option; Vista's sheet now wears its
    /// own glass frame, darker, with Vista's shorter caption
    /// buttons and its "?" beside the X).
    pub era: crate::aero_frame::Era,
}

/// The frame's thickness left, right and below, and the rows above the client (frame and
/// caption), at 96 DPI: Windows 7's Taskbar and Start Menu Properties, measured (414 x 461, its
/// client 8 in and 30 down).
pub const BORDER: i32 = 8;
pub const TOP: i32 = 30;

/// Where the classic picture goes in the window: its client (inside the classic frame of
/// `window::FRAME` and below its `window::CLIENT_Y` caption rows) stays where Windows 7 puts it.
pub const OFFSET: (i32, i32) = (BORDER - crate::window::FRAME, TOP - crate::window::CLIENT_Y);

/// The window's size round a classic window of `classic` size.
pub const fn outer(classic: (i32, i32)) -> (i32, i32) {
    (classic.0 + 2 * OFFSET.0, classic.1 + OFFSET.1 + OFFSET.0)
}

/// The client inside a window `w` x `h`.
pub const fn client(w: i32, h: i32) -> Rect {
    Rect::new(BORDER, TOP, w - 2 * BORDER, h - TOP - BORDER)
}

/// The caption's X in a window `width` wide: 49 x 21, 6 from the right (DWM's caption button
/// bounds, measured: 359 to 408 in a 414-wide sheet); under Basic 31 x 17, 10 from the right and
/// 10 down (the contributor's VM's sheet with DWM's frame off: 373 to 403, rows 10 to 26). Windows 7's sheet has
/// no "?".
pub const fn close_button(width: i32, basic: bool) -> Rect {
    close_button_era(width, basic, crate::aero_frame::Era::Seven)
}

/// The caption X of `era`'s sheet: 7's measured 49x21; Vista's
/// 44x19 (atlas picture 46x20, padding clipped; measured in the ISO
/// theme 2026-12-23), both 6 from the right.
pub const fn close_button_era(width: i32, basic: bool, era: crate::aero_frame::Era) -> Rect {
    if basic {
        Rect::new(width - 41, 10, 31, 17)
    } else {
        let (w, h) = era.button_size(crate::aero_frame::Button::Close);
        Rect::new(width - era.close_right() - w, 0, w, h)
    }
}

/// Vista's sheet "?" (context help), touching the X's left as DWM
/// lays caption buttons: 26x19, Vista's other caption buttons' size
/// (atlas picture 28x20, padding clipped; measured in the ISO theme
/// 2026-12-23).
pub const fn help_button(width: i32) -> Rect {
    let close = close_button_era(width, false, crate::aero_frame::Era::Vista);
    Rect::new(close.x - 26, 0, 26, 19)
}

const CLOSE: Row = Row { name: "close button", bytes: pic!("seven/dwm-close", 51, 88), width: 51, states: 4, margins: (20, 20, 6, 8), tile: false, premultiplied: false };
const CLOSE_INACTIVE: Row =
    Row { name: "inactive close button", bytes: pic!("seven/dwm-close-inactive", 50, 88), width: 50, states: 4, margins: (20, 20, 6, 8), tile: false, premultiplied: false };
const CLOSE_GLYPH: Row =
    Row { name: "close glyph", bytes: pic!("seven/dwm-close-glyph", 13, 56), width: 13, states: 4, margins: (0, 0, 0, 0), tile: false, premultiplied: false };
const CLOSE_GLOW: Row =
    Row { name: "close glow", bytes: pic!("seven/dwm-close-glow", 66, 40), width: 66, states: 1, margins: (9, 8, 8, 7), tile: false, premultiplied: false };

const BASIC_CAPTION: Row =
    Row { name: "Basic caption", bytes: pic!("seven/basic-caption", 66, 58), width: 66, states: 2, margins: (28, 35, 9, 17), tile: false, premultiplied: true };
const BASIC_LEFT: Row =
    Row { name: "Basic frame left", bytes: pic!("seven/basic-frame-left", 8, 184), width: 8, states: 2, margins: (2, 1, 91, 0), tile: false, premultiplied: true };
const BASIC_RIGHT: Row =
    Row { name: "Basic frame right", bytes: pic!("seven/basic-frame-right", 8, 184), width: 8, states: 2, margins: (1, 2, 91, 0), tile: false, premultiplied: true };
const BASIC_BOTTOM: Row =
    Row { name: "Basic frame bottom", bytes: pic!("seven/basic-frame-bottom", 5, 6), width: 5, states: 2, margins: (2, 2, 0, 2), tile: false, premultiplied: true };
const BASIC_CLOSE: Row = Row { name: "Basic close", bytes: pic!("seven/basic-close", 28, 136), width: 28, states: 8, margins: (2, 2, 7, 7), tile: false, premultiplied: true };
const BASIC_CLOSE_GLYPH: Row =
    Row { name: "Basic close glyph", bytes: pic!("seven/basic-close-glyph", 13, 104), width: 13, states: 8, margins: (0, 0, 0, 0), tile: false, premultiplied: true };

/// The caption's title: Segoe UI 9 pt, black on a white glow, where Windows 7 puts it after the
/// sheet's 16-pixel icon at (8, 7) (measured: ink from x 29, capitals on rows 10 to 18).
const TITLE_X: i32 = 29;
const TITLE_Y: i32 = 7;
const ICON: crate::art::Pic = pic!("seven/sheet-icon", 16, 16);
const BASIC_ICON: crate::art::Pic = pic!("seven/sheet-icon-basic", 16, 16);

/// Taskbar and Start Menu Properties' icon where Windows 7's caption puts it (the property sheets
/// draw it over `frame`'s caption; other windows have their own).
pub fn sheet_icon(fb: &mut Framebuffer, glass: &Glass) {
    // Basic's caption is taller round its icon and title (measured as for `close_button`).
    let (icon, at) = if glass.basic { (BASIC_ICON, (10, 10)) } else { (ICON, (8, 7)) };
    fb.draw_icon(&crate::luna::icon_of(icon, 16), at.0, at.1);
}

/// Paints Windows 7's frame round the client already in `fb` (the whole window): DWM's glass frame
/// and caption (`seven::flyout`'s, round this client), the title on its glow, and the X
/// alone (DWMWindow part 9, or 10 when the window is not in front) with its state (hot under the
/// pointer, held down) and its glow while hot.
pub fn frame(fb: &mut Framebuffer, glass: &Glass, title: &str, close: (Rect, bool)) {
    let (w, h) = (fb.width, fb.height);
    let inside = client(w, h);
    if glass.basic {
        basic_frame(fb, glass, title, close);
        return;
    }
    let [l, t, r, b] = crate::seven::flyout::SHADOW;
    // What is behind the frame's see-through edge: the glass (the screen, blurred) stands in.
    let mut canvas = Framebuffer::new(w + l + r, h + t + b, 0xFF00_0000);
    canvas.blit(&glass.glass, l, t);
    crate::seven::flyout::paint_around(&mut canvas, crate::seven::Dpi::P100, l, t, w, h, inside, &glass.glass, glass.at, glass.screen);
    for y in 0..h {
        for x in 0..w {
            if !inside.contains(x, y) {
                let p = canvas.get(x + l, y + t);
                fb.set(x, y, if glass.active { p } else { paler(p) });
            }
        }
    }
    let font = crate::text::segoe_caption();
    glow(fb, TITLE_X, TITLE_Y, title);
    // ClearType over the glow, colour fringes and all (the contributor's VM's caption; not composited grey).
    caption_title(fb, font, title, (TITLE_X, TITLE_Y));
    let (r, held) = close;
    let state = if held && is_hot(r) { 2 } else { i32::from(is_hot(r)) };
    // The era's own caption bitmaps when the pack stands (Athrio,
    // 2026-12-23): close-alone + glyph + glow, Vista's "?" button and
    // glyph beside it -- all cut from the person's aero.msstyles.
    // Without the pack the measured pictures below stand (reduced mode).
    if let Some(pack) = crate::aero_frame::caption_pack(glass.era) {
        let placed = |button, rect, pressed| crate::aero_frame::PlacedButton {
            button,
            rect,
            enabled: true,
            pressed,
        };
        let mut buttons = Vec::new();
        if glass.era == crate::aero_frame::Era::Vista {
            buttons.push(placed(crate::aero_frame::Button::Help, help_button(w), false));
        }
        buttons.push(placed(crate::aero_frame::Button::Close, r, held));
        let hot = buttons.iter().find(|b| is_hot(b.rect)).map(|b| b.button);
        crate::aero_frame::paint_pack_buttons(fb, &pack, &buttons, glass.active, hot);
        return;
    }
    let row = if glass.active { &CLOSE } else { &CLOSE_INACTIVE };
    // DWM fades the X, its glow and all (`aero_motion`).
    crate::aero_motion::fade(fb, "caption close", state, Rect::new(r.x - 9, r.y - 8, r.w + 18, r.h + 15), None, |fb, s| close_x(fb, row, r, s));
    if glass.era == crate::aero_frame::Era::Vista {
        // Vista's "?" beside the X: the same glass button dress
        // (the close row's picture laid over its rect, glyph cut
        // away by the margins), a "?" in the caption letters.
        let help = help_button(w);
        let held_help = false;
        let _ = held_help;
        lay(fb, row, state, help);
        let font = crate::text::segoe_caption();
        let x = help.x + (help.w - font.measure("?")) / 2;
        glow(fb, x, 2, "?");
        caption_title(fb, font, "?", (x, 2));
    }
}

/// The caption's X over `r` in `state` (normal, hot, pressed) with its glow while hot.
fn close_x(fb: &mut Framebuffer, row: &Row, r: Rect, state: i32) {
    // The picture keeps a padding column left and right and a row below, and its first row lies
    // under the frame's top line: DWM shows it clipped to the button below that line (the contributor's VM at 96
    // DPI, 2026-12-10: row 0 is the frame's dark line, rows 1 on the picture's).
    // The glow under the button, hot and held (the contributor's VM's X matched within 7 levels on average
    // both ways, its top line the glow over the frame's).
    if state != 0 {
        lay(fb, &CLOSE_GLOW, 0, Rect::new(r.x - 9, r.y - 8, r.w + 18, r.h + 15));
    }
    let outside: Vec<(i32, i32, u32)> = (r.y..=r.bottom())
        .flat_map(|y| (r.x - 1..=r.right()).map(move |x| (x, y)))
        .filter(|&(x, y)| (!r.contains(x, y) || y == r.y) && x >= 0 && y >= 0 && x < fb.width && y < fb.height)
        .map(|(x, y)| (x, y, fb.get(x, y)))
        .collect();
    lay(fb, row, state, Rect::new(r.x - 1, r.y, r.w + 2, r.h + 1));
    for (x, y, c) in outside {
        fb.set(x, y, c);
    }
    // The glyph's picture repeats its outer columns: DWM shows its 11 middle ones (the contributor's VM at 96
    // DPI, 2026-12-10: the X's ink from column 20 to 30 of the button).
    let g = Rect::new(r.x + 19, r.y + 3, CLOSE_GLYPH.width, CLOSE_GLYPH.picture().height / CLOSE_GLYPH.states);
    let edges: Vec<(i32, i32, u32)> = (g.y..g.bottom()).flat_map(|y| [(g.x, y), (g.right() - 1, y)]).filter(|&(x, y)| x >= 0 && y >= 0 && x < fb.width && y < fb.height).map(|(x, y)| (x, y, fb.get(x, y))).collect();
    lay(fb, &CLOSE_GLYPH, state, g);
    for (x, y, c) in edges {
        fb.set(x, y, c);
    }
}

/// A window's frame when it is not in front: its active glass made paler, channel by channel (fitted
/// to the contributor's VM's sheet in front and not over the same screen, the caption's glass: within 7 for half
/// the pixels, PROVISIONAL elsewhere on the frame).
fn paler(p: u32) -> u32 {
    let ch = |s: u32, k: f32, c: f32| ((((p >> s) & 255) as f32 * k + c + 0.5) as u32).min(255) << s;
    0xFF00_0000 | ch(16, 0.777, 1.8) | ch(8, 0.884, 21.1) | ch(0, 1.104, 12.1)
}

/// Windows 7 Basic's frame (uxtheme's Window parts, opaque) round the client in `fb`: the caption,
/// the frame's sides and bottom, the title in black, the "?" and the X with their state.
fn basic_frame(fb: &mut Framebuffer, glass: &Glass, title: &str, close: (Rect, bool)) {
    let (w, h) = (fb.width, fb.height);
    // The round corners show what is behind the window: the glass stands in.
    for y in 0..h {
        for x in 0..w {
            if !client(w, h).contains(x, y) {
                fb.set(x, y, glass.glass.get(x.clamp(0, (glass.glass.width - 1).max(0)), y.clamp(0, (glass.glass.height - 1).max(0))));
            }
        }
    }
    // The pictures' second state, and the X's last four, are the window's when it is not in front.
    let behind = i32::from(!glass.active);
    // The era's own Basic pictures when the pack stands (Athrio,
    // 2026-12-23): Window parts' IMAGE bitmaps from the person's
    // aero.msstyles, premultiplied as stored. Without the pack the
    // measured pictures below stand (reduced mode).
    let pack = crate::aero_frame::caption_pack(glass.era);
    let lay_basic = |fb: &mut Framebuffer, name: &str, row: &Row, state: i32, r: Rect| {
        match pack.as_ref().and_then(|p| p.get(name)) {
            Some(pic) => {
                let mut pic = pic.clone();
                for p in &mut pic.pixels {
                    let a = *p >> 24;
                    if a > 0 && a < 255 {
                        let up = |s: u32| ((((*p >> s) & 255) * 255).div_ceil(a)).min(255) << s;
                        *p = a << 24 | up(16) | up(8) | up(0);
                    }
                }
                crate::xp::paint_part(fb, &pic, row.states, state, row.margins, r, row.tile);
            }
            None => lay(fb, row, state, r),
        }
    };
    lay_basic(fb, "caption/basic-caption", &BASIC_CAPTION, behind, Rect::new(0, 0, w, TOP));
    lay_basic(fb, "caption/basic-frame-left", &BASIC_LEFT, behind, Rect::new(0, TOP, BORDER, h - TOP - BORDER));
    lay_basic(fb, "caption/basic-frame-right", &BASIC_RIGHT, behind, Rect::new(w - BORDER, TOP, BORDER, h - TOP - BORDER));
    lay_basic(fb, "caption/basic-frame-bottom", &BASIC_BOTTOM, behind, Rect::new(0, h - BORDER, w, BORDER));
    let font = crate::text::segoe_caption();
    // One pixel right of and four below DWM's, at GDI's whole-pixel advances (measured as for
    // `close_button`).
    // Behind, the title is the theme's inactive caption text, 434E54 (the contributor's VM's).
    font.draw(fb, TITLE_X + 1, TITLE_Y + 4, title, if glass.active { TEXT } else { 0xFF43_4E54 });
    let (r, held) = close;
    let state = if held && is_hot(r) { 2 } else { i32::from(is_hot(r)) } + 4 * behind;
    lay_basic(fb, "caption/basic-close", &BASIC_CLOSE, state, r);
    let gh = BASIC_CLOSE_GLYPH.picture().height / BASIC_CLOSE_GLYPH.states;
    lay_basic(fb, "caption/basic-glyph-close", &BASIC_CLOSE_GLYPH, state, Rect::new(r.x + (r.w - BASIC_CLOSE_GLYPH.width) / 2, r.y + (r.h - gh) / 2, BASIC_CLOSE_GLYPH.width, gh));
}

/// The white glow behind a caption's title (DrawThemeTextEx's): a soft white box round the title's
/// line, not round each letter (fitted on the contributor's VM over its known glass, within 0.05: 0.42 inside, its
/// edges blurred as by a Gaussian of 8.2 pixels across and 2.5 down, half way 4.1 left of where the
/// title starts, 0.6 past its end, 1.3 above its cell and 2.4 below).
fn glow(fb: &mut Framebuffer, x: i32, y: i32, text: &str) {
    let font = crate::text::segoe_caption();
    const STRENGTH: f32 = 0.42;
    const ACROSS: f32 = 8.2;
    const DOWN: f32 = 2.5;
    let (x0, x1) = (x as f32 - 4.1, x as f32 + caption_width(text) + 0.6);
    let (y0, y1) = (y as f32 - 1.3, (y + font.height) as f32 + 2.4);
    // The share of a Gaussian-blurred edge from `a` to `b` at `t` (a pixel's centre).
    let inside = |t: f32, a: f32, b: f32, s: f32| 0.5 * (erf((t - a) / (s * std::f32::consts::SQRT_2)) - erf((t - b) / (s * std::f32::consts::SQRT_2)));
    let reach = 3 * ACROSS as i32;
    for py in (y0 as i32 - 3 * DOWN as i32).max(0)..((y1 as i32) + 3 * DOWN as i32).min(fb.height) {
        for px in (x0 as i32 - reach).max(0)..((x1 as i32) + reach).min(fb.width) {
            let alpha = STRENGTH * inside(px as f32 + 0.5, x0, x1, ACROSS) * inside(py as f32 + 0.5, y0, y1, DOWN);
            let under = fb.get(px, py);
            let mix = |s: u32| (((under >> s) & 255) as f32 * (1.0 - alpha) + 255.0 * alpha + 0.5) as u32;
            fb.set(px, py, 0xFF00_0000 | mix(16) << 16 | mix(8) << 8 | mix(0));
        }
    }
}

/// Windows 7's open drop-down list over `fb` at `frame` (the list window: rows of 13 from one row
/// down), measured on the contributor's VM's Taskbar location list: the top line ABADB3, the sides DBDCE3, the
/// bottom E3E9EF with F6F6F8 corners, white rows, the one under the pointer 3399FF with white text,
/// the text two pixels in (the top's corners EAEBEC); and its drop shadow (CS_DROPSHADOW): black
/// at 0.443 at most, fading out over 5 pixels right and below, in over 5 from 5 in from the left
/// and top.
pub fn open_list(fb: &mut Framebuffer, font: &Font, frame: Rect, choices: &[&str], hover: usize) {
    const FADE: [f32; 5] = [0.027, 0.124, 0.38, 0.74, 1.0];
    const LEAD: [f32; 5] = [0.0, 0.115, 0.336, 0.664, 0.885];
    let (r, b) = (frame.right(), frame.bottom());
    // The shadow, only where it falls on the canvas.
    for y in (frame.y + 4).max(0)..(b + 5).min(fb.height) {
        for x in (frame.x + 4).max(0)..(r + 5).min(fb.width) {
            if frame.contains(x, y) {
                continue;
            }
            let along = |v: i32, lo: i32, hi: i32| if v - lo < 5 { LEAD[(v - lo) as usize] } else { FADE[(hi + 4 - v).clamp(0, 4) as usize] };
            let alpha = 0.443 * along(x, frame.x + 4, r) * along(y, frame.y + 4, b);
            let under = fb.get(x, y);
            let dim = |s: u32| ((((under >> s) & 255) as f32 * (1.0 - alpha) + 0.5) as u32) << s;
            fb.set(x, y, 0xFF00_0000 | dim(16) | dim(8) | dim(0));
        }
    }
    fb.fill(frame, 0xFFFF_FFFF);
    fb.fill(Rect::new(frame.x, frame.y, frame.w, 1), 0xFFAB_ADB3);
    fb.fill(Rect::new(frame.x, frame.y + 1, 1, frame.h - 1), 0xFFDB_DCE3);
    fb.fill(Rect::new(r - 1, frame.y + 1, 1, frame.h - 1), 0xFFDB_DCE3);
    fb.fill(Rect::new(frame.x, b - 1, frame.w, 1), 0xFFE3_E9EF);
    fb.set(frame.x, frame.y, 0xFFEA_EBEC);
    fb.set(r - 1, frame.y, 0xFFEA_EBEC);
    fb.set(frame.x, b - 1, 0xFFF6_F6F8);
    fb.set(r - 1, b - 1, 0xFFF6_F6F8);
    for (i, label) in choices.iter().enumerate() {
        let row = Rect::new(frame.x + 1, frame.y + 1 + 13 * i as i32, frame.w - 2, 13);
        let color = if i == hover {
            fb.fill(row, 0xFF33_99FF);
            0xFFFF_FFFF
        } else {
            TEXT
        };
        font.draw_clipped(fb, row.x, row.x + 2, row.y, label, color);
    }
}

fn caption_advance(ch: char) -> f32 {
    let units = (ch as usize).checked_sub(32).and_then(|i| CAPTION_ADVANCES.get(i)).copied().unwrap_or(1104);
    f32::from(units) * 12.0 / 2048.0
}

fn caption_width(title: &str) -> f32 {
    title.chars().map(caption_advance).sum()
}

/// The caption's title, letter by letter at Windows 7's unrounded pen.
fn caption_title(fb: &mut Framebuffer, font: &Font, title: &str, (x, y): (i32, i32)) {
    let mut pen = x as f32;
    let mut buf = [0; 4];
    for ch in title.chars() {
        font.draw(fb, pen.ceil() as i32, y, ch.encode_utf8(&mut buf), TEXT);
        pen += caption_advance(ch);
    }
}

/// The error function (Abramowitz and Stegun 7.1.26, within 1.5e-7).
fn erf(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.327_591_1 * x.abs());
    let y = 1.0 - (((((1.061_405_4 * t - 1.453_152_1) * t) + 1.421_413_8) * t - 0.284_496_74) * t + 0.254_829_6) * t * (-x * x).exp();
    y.copysign(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list past the canvas's edge casts its shadow only on the canvas (reading under it
    /// past the bottom panicked).
    #[test]
    fn an_open_lists_shadow_stays_on_the_canvas() {
        let mut fb = Framebuffer::new(40, 30, 0xFFFF_FFFF);
        open_list(&mut fb, crate::text::tahoma_cleartype(false), Rect::new(10, 5, 30, 28), &["A", "B"], 0);
        assert_eq!((fb.width, fb.height, fb.pixels.len()), (40, 30, 1200));
    }

    /// Every picture holds its states whole (the art's sizes against the table).
    #[test]
    fn every_part_holds_its_states() {
        let frame = [CLOSE, CLOSE_GLYPH, CLOSE_GLOW, BASIC_CAPTION, BASIC_LEFT, BASIC_RIGHT, BASIC_BOTTOM, BASIC_CLOSE, BASIC_CLOSE_GLYPH];
        for row in TABLE.into_iter().chain(frame) {
            let p = row.picture();
            assert_eq!(p.height % row.states, 0, "{}", row.name);
            assert!(p.width > row.margins.0 + row.margins.1 || row.tile || row.margins == (0, 0, 0, 0), "{}", row.name);
        }
    }

    /// A 75 x 23 push button at rest is aero.msstyles' first state, its middle stretched: its top
    /// row see-through (the face shows), then the 707070 line, and its middle column the picture's.
    #[test]
    fn a_push_button_is_the_themes_picture() {
        let mut fb = Framebuffer::new(75, 23, 0xFFF0_F0F0);
        crate::luna_controls::with_hot(None, || {
            let font = crate::text::segoe(12, false);
            push_button(&mut fb, font, Rect::new(0, 0, 75, 23), "", false, false, false, true, false);
        });
        let pic = PUSH_BUTTON.picture();
        assert_eq!(fb.get(37, 0), 0xFFF0_F0F0);
        assert_eq!(fb.get(37, 1) & 0xFF_FFFF, pic.pixels[13 + 6] & 0xFF_FFFF);
        assert_eq!(fb.get(37, 11) & 0xFF_FFFF, pic.pixels[11 * 13 + 6] & 0xFF_FFFF);
    }

    /// Windows 7's Taskbar and Start Menu Properties, measured on the contributor's VM: a 414 x 461 window,
    /// its client from (8, 30) 398 x 423, its X over 359 to 408 and rows 0 to 20.
    #[test]
    fn the_frame_is_windows_7s_sheet() {
        assert_eq!(client(414, 461), Rect::new(8, 30, 398, 423));
        assert_eq!(close_button(414, false), Rect::new(359, 0, 49, 21));
        assert_eq!(close_button(414, true), Rect::new(373, 10, 31, 17));
    }
}
