//! The Luna skin of the control kit (XP's controls, 2026-12-02): under the XP style every kit
//! control in every Bevel95 window is drawn as XP's Luna theme drew it. The shared control painters
//! (`dialog::push_button`, `well`, `drop_down`, `properties::check_box`, `group_box`, `tab`, the
//! option buttons, the property sheet's page) ask the theme's colours (`Colors::luna`, only
//! `theme::WINXP_DIALOGS`) and hand over to this table; the classic looks and the 7 style never get
//! here, so their path is untouched.
//!
//! The table: one row per control part, its picture (luna.msstyles' own bitmap, `xp/luna-*` in
//! bevel-art), how many states it holds one under the other, its margins (left, right, top, bottom)
//! and whether the middle is stretched or tiled; drawn by XP's theme rule (`xp::paint_part`, through
//! `luna::lay_part` so that a part with a larger master would be laid from it above size 1; none of
//! these has one yet: they are enlarged with the window). The measurements are the XP programs'
//! survey, section 4 (`private/probes/xp-programs/notes.md`) and the theme's text
//! (`luna-controls-ini.txt`); docs/theme-spec.md, "XP's controls".
//!
//! The pointer: a control under it shows its hot state. The window host tells where the pointer is
//! while it paints (`with_hot`), and paints again only when the part under the pointer changes (no
//! timer while nothing moves).

use std::cell::Cell;

use crate::art::Look;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::luna::Part;
use crate::text::Font;

/// The colours of Luna's controls (the theme's text and the survey).
pub const TEXT: u32 = 0xFF00_0000;
/// Grayed text of a themed control (push button, check box, radio button, edit box).
pub const DISABLED_TEXT: u32 = 0xFFA1_A192;
/// A group box's caption.
pub const GROUP_CAPTION: u32 = 0xFF00_46D5;
/// An edit box's, list box's and combo box's 1-pixel border, and its inside.
pub const FIELD_BORDER: u32 = 0xFF7F_9DB9;
pub const FIELD_FILL: u32 = 0xFFFF_FFFF;
/// A grayed edit box's inside.
pub const FIELD_DISABLED: u32 = 0xFFEB_EBE4;
/// The tab page's edge.
pub const PANE_EDGE: u32 = 0xFF91_9B9C;
/// A link (the About box's EULA link).
pub const LINK: u32 = 0xFF00_0080;
/// The selection in a list (`Colors::menu_highlight` under XP is the same).
pub const SELECTION: u32 = 0xFF31_6AC5;

/// A control's state, in the order luna stores them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Normal = 0,
    Hot = 1,
    Pressed = 2,
    Disabled = 3,
}

/// One row of the table: a part's picture, its states and its margins.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub name: &'static str,
    bytes: crate::art::Pic,
    pub width: i32,
    pub states: i32,
    pub margins: (i32, i32, i32, i32),
    pub tile: bool,
}

impl Row {
    pub fn picture(&self) -> Icon {
        crate::luna::icon_of(self.bytes, self.width)
    }
}

macro_rules! pic {
    ($name:literal, $w:literal, $h:literal) => {
        crate::art::pic_exactly::<{ $w * $h * 4 }>($name, Look::WinXp)
    };
}

/// Button: normal, hot, pressed, disabled, defaulted (23 rows each); 8, 8, 9, 9, stretched.
pub const PUSH_BUTTON: Row =
    Row { name: "push button", bytes: pic!("xp/luna-push-button", 20, 115), width: 20, states: 5, margins: (8, 8, 9, 9), tile: false };
/// CheckBox13: unchecked, checked, mixed, each normal, hot, pressed, disabled; its true size.
pub const CHECK_BOX: Row =
    Row { name: "check box", bytes: pic!("xp/luna-check-box", 13, 156), width: 13, states: 12, margins: (0, 0, 0, 0), tile: false };
/// RadioButton13: unchecked then checked, each normal, hot, pressed, disabled; its true size.
pub const RADIO_BUTTON: Row =
    Row { name: "radio button", bytes: pic!("xp/luna-radio-button", 13, 104), width: 13, states: 8, margins: (0, 0, 0, 0), tile: false };
/// GroupBox: the rounded line, 4, 4, 4, 4, tiled, its middle see-through.
pub const GROUP_BOX: Row =
    Row { name: "group box", bytes: pic!("xp/luna-group-box", 22, 20), width: 22, states: 1, margins: (4, 4, 4, 4), tile: true };
/// ComboButton: normal, hot, pressed, disabled; 3, 3, 3, 3, stretched; and its glyph (true size).
pub const COMBO_BUTTON: Row =
    Row { name: "combo button", bytes: pic!("xp/luna-combo-button", 15, 64), width: 15, states: 4, margins: (3, 3, 3, 3), tile: false };
pub const COMBO_GLYPH: Row =
    Row { name: "combo glyph", bytes: pic!("xp/luna-combo-glyph", 10, 28), width: 10, states: 4, margins: (0, 0, 0, 0), tile: false };
/// TabPaneEdge: the page's frame, 2, 4, 2, 4, stretched; TabBackground: the page's body, 1:1 (`page`).
pub const TAB_PANE: Row =
    Row { name: "tab pane", bytes: pic!("xp/luna-tab-pane", 48, 48), width: 48, states: 1, margins: (2, 4, 2, 4), tile: false };
pub const TAB_BODY: Row =
    Row { name: "tab body", bytes: pic!("xp/luna-tab-body", 10, 600), width: 10, states: 1, margins: (0, 0, 0, 0), tile: true };
/// The spin buttons' halves (normal, hot, pressed, disabled; 4, 4, 4, 4) and their glyphs.
pub const SPIN_UP: Row =
    Row { name: "spin up", bytes: pic!("xp/luna-spin-up", 15, 64), width: 15, states: 4, margins: (4, 4, 4, 4), tile: false };
pub const SPIN_DOWN: Row =
    Row { name: "spin down", bytes: pic!("xp/luna-spin-down", 15, 64), width: 15, states: 4, margins: (4, 4, 4, 4), tile: false };
pub const SPIN_UP_GLYPH: Row =
    Row { name: "spin up glyph", bytes: pic!("xp/luna-spin-up-glyph", 7, 24), width: 7, states: 4, margins: (0, 0, 0, 0), tile: false };
pub const SPIN_DOWN_GLYPH: Row =
    Row { name: "spin down glyph", bytes: pic!("xp/luna-spin-down-glyph", 7, 24), width: 7, states: 4, margins: (0, 0, 0, 0), tile: false };

/// Every row of the table (the masters table in private/todo.md lists the same).
pub const TABLE: [Row; 13] =
    [PUSH_BUTTON, CHECK_BOX, RADIO_BUTTON, GROUP_BOX, COMBO_BUTTON, COMBO_GLYPH, TAB_PANE, TAB_BODY, SPIN_UP, SPIN_DOWN, SPIN_UP_GLYPH, SPIN_DOWN_GLYPH, TAB_ITEM_ROW];

/// The tab (luna's Tab.TopTabItem, the same picture the folder windows' tabs use): normal, hot,
/// selected, disabled, focused; 6, 6, 6, 6.
const TAB_ITEM_ROW: Row =
    Row { name: "tab", bytes: pic!("xp/tab-item", 18, 90), width: 18, states: 5, margins: (6, 6, 6, 6), tile: false };

/// The push button's room for its focus rectangle (ContentMargins 3): the dots 3 inside its edge.
pub const FOCUS_INSET: i32 = 3;
/// The label of a check box or radio button: 17 from the picture's left (the box and 4 pixels).
pub const LABEL_X: i32 = 17;

thread_local! {
    /// Where the pointer is in the picture being painted (1x), while the host paints a window.
    static HOT: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

/// Runs `f` (a window's 1x painting) with the pointer at `at` (`None`: not on the window, or a
/// button held).
pub fn with_hot<R>(at: Option<(i32, i32)>, f: impl FnOnce() -> R) -> R {
    let outer = HOT.with(|h| h.replace(at));
    let out = f();
    HOT.with(|h| h.set(outer));
    out
}

/// Where the pointer is now (`with_hot`).
pub fn hot() -> Option<(i32, i32)> {
    HOT.with(Cell::get)
}

/// Whether the pointer is on `r` now.
pub fn is_hot(r: Rect) -> bool {
    HOT.with(Cell::get).is_some_and(|(x, y)| r.contains(x, y))
}

/// The state a control in `r` shows.
pub fn state_of(r: Rect, pressed: bool, enabled: bool) -> State {
    if !enabled {
        State::Disabled
    } else if pressed {
        State::Pressed
    } else if is_hot(r) {
        State::Hot
    } else {
        State::Normal
    }
}

fn lay(fb: &mut Framebuffer, row: &Row, state: i32, r: Rect) {
    if row.tile {
        crate::xp::paint_part(fb, &row.picture(), row.states, state, row.margins, r, true);
    } else {
        // The tab is the folder windows' tab picture and takes its masters (`Part::Tab`).
        let part = if row.name == TAB_ITEM_ROW.name { Part::Tab } else { Part::Control(row.name) };
        crate::luna::lay_part(fb, part, &row.picture(), row.states, state, row.margins, r);
    }
}

/// A push button over `r` (the alpha ring is the rectangle's outer pixel): its state, the label in
/// the middle as Windows centres it (it does not move when pressed), black or grayed A1A192, and the
/// focus dots 3 inside when it has the keyboard's focus and the keys are shown. `default`: the
/// default (or focused) button's blue rim when it is neither held nor under the pointer.
#[allow(clippy::too_many_arguments)]
pub fn push_button(fb: &mut Framebuffer, font: &Font, r: Rect, label: &str, default: bool, pressed: bool, focused: bool, enabled: bool, keys: bool) {
    let state = match state_of(r, pressed, enabled) {
        State::Normal if default => 4,
        s => s as i32,
    };
    lay(fb, &PUSH_BUTTON, state, r);
    // XP's themed caption stands half the spare rows down, rounded down (one row lower than the
    // classic rule on an odd height: Solitaire's 23-row OK and Cancel, `winxp-truecolor-sol-options`;
    // Minesweeper's 26-row buttons the same as before).
    let w = font.measure_label(label);
    let at = (r.x + (r.w - w) / 2, r.y + (r.h - font.height) / 2);
    font.draw_label(fb, at, label, i32::MAX, if enabled { TEXT } else { DISABLED_TEXT }, keys);
    if focused {
        crate::dialog::focus_dots(fb, r.inset(FOCUS_INSET, FOCUS_INSET, FOCUS_INSET, FOCUS_INSET), (r.x, r.y), TEXT);
    }
}

/// Only the button's picture (a caller that draws its own caption: Calculator's keys).
pub fn push_button_face(fb: &mut Framebuffer, r: Rect, pressed: bool, enabled: bool) {
    let state = state_of(r, pressed, enabled) as i32;
    lay(fb, &PUSH_BUTTON, state, r);
}

/// A check box's 13-pixel picture at (x, y).
pub fn check_box(fb: &mut Framebuffer, x: i32, y: i32, checked: bool, pressed: bool, enabled: bool) {
    let r = Rect::new(x, y, 13, 13);
    let state = i32::from(checked) * 4 + state_of(r, pressed, enabled) as i32;
    lay(fb, &CHECK_BOX, state, r);
}

/// A radio button's 13-pixel picture at (x, y) (its see-through corners show what is under).
pub fn radio_button(fb: &mut Framebuffer, x: i32, y: i32, checked: bool, pressed: bool, enabled: bool) {
    let r = Rect::new(x, y, 13, 13);
    let state = i32::from(checked) * 4 + state_of(r, pressed, enabled) as i32;
    lay(fb, &RADIO_BUTTON, state, r);
}

/// A group box over `r` (the classic group box's rectangle): Luna's rounded D0D0BF line, the caption
/// in 0046D5 where the classic one stands, on a gap in the top line that shows what was under it.
pub fn group_box(fb: &mut Framebuffer, font: &Font, r: Rect, label: &str, keys: bool) {
    let text_x = r.x + 9;
    let gap = Rect::new(text_x - 2, r.y, font.measure_label(label) + 4, 2);
    let inside = |x: i32, y: i32| (0..fb.width).contains(&x) && (0..fb.height).contains(&y);
    let under: Vec<u32> = (0..gap.h)
        .flat_map(|dy| (0..gap.w).map(move |dx| (gap.x + dx, gap.y + dy)))
        .map(|(x, y)| if inside(x, y) { fb.get(x, y) } else { 0 })
        .collect();
    lay(fb, &GROUP_BOX, 0, r);
    if !label.is_empty() {
        for dy in 0..gap.h {
            for dx in 0..gap.w {
                fb.set(gap.x + dx, gap.y + dy, under[(dy * gap.w + dx) as usize]);
            }
        }
    }
    font.draw_label(fb, (text_x, r.y - 6), label, i32::MAX, GROUP_CAPTION, keys);
}

/// An edit box's, list box's or combo box's frame over `r`: the 1-pixel border and its inside
/// (white, or EBEBE4 grayed). Gives back the classic well's inside (2 in), where the classic
/// painters put their text, so that every caller's text stays in its place.
pub fn field(fb: &mut Framebuffer, r: Rect, enabled: bool) -> Rect {
    fb.frame(r, FIELD_BORDER, FIELD_BORDER);
    fb.fill(r.inset(1, 1, 1, 1), if enabled { FIELD_FILL } else { FIELD_DISABLED });
    r.inset(2, 2, 2, 2)
}

/// A combo box's drop button over `r` (the classic button's rectangle inside the field): the
/// button's picture one pixel in, its glyph in the middle.
pub fn combo_button(fb: &mut Framebuffer, r: Rect, pressed: bool, enabled: bool) {
    let state = state_of(r, pressed, enabled) as i32;
    fb.fill(r, FIELD_FILL);
    let b = Rect::new(r.x + 1, r.y, r.w - 1, r.h);
    lay(fb, &COMBO_BUTTON, state, b);
    let gw = COMBO_GLYPH.width;
    let gh = 7;
    let at = Rect::new(b.x + (b.w - gw) / 2, b.y + (b.h - gh) / 2, gw, gh);
    lay(fb, &COMBO_GLYPH, state, at);
}

/// One half of a spin control over `r`.
pub fn spin(fb: &mut Framebuffer, r: Rect, up: bool, pressed: bool, enabled: bool) {
    let state = state_of(r, pressed, enabled) as i32;
    lay(fb, if up { &SPIN_UP } else { &SPIN_DOWN }, state, r);
    let glyph = if up { &SPIN_UP_GLYPH } else { &SPIN_DOWN_GLYPH };
    let at = Rect::new(r.x + (r.w - 7) / 2, r.y + (r.h - 6) / 2, 7, 6);
    lay(fb, glyph, state, at);
}

/// A tab over `r` (the classic tab's rectangle; the tab in front is given 2 taller and 2 wider each
/// side, as the classic painter gives it): `front` its selected state, else hot under the pointer.
pub fn tab(fb: &mut Framebuffer, r: Rect, front: bool) {
    let state = if front {
        2
    } else {
        i32::from(is_hot(r))
    };
    lay(fb, &TAB_ITEM_ROW, state, Rect::new(r.x, r.y, r.w, r.h + 1));
}

/// Where the page's body starts below the page's top (its rows 1:1; PROVISIONAL: the closest of 0 to
/// 5 to the capture).
const BODY_TOP: i32 = 2;

/// A property sheet's page over `r` (the classic page frame's rectangle): the pane's 919B9C edge and
/// the body's light gradient, its rows 1:1 from the top (FCFCFE at the top to F4F3EE further down),
/// inside the pane's white inner line on the right (the 2026-12-02 comparison with XP's Display
/// Properties: the body had covered the pane's right line, and XP does not stretch it).
pub fn page(fb: &mut Framebuffer, r: Rect) {
    lay(fb, &TAB_PANE, 0, r);
    // (the pane's 919B9C line is its outer column and row on the left and top, the third from the
    // edge on the right and bottom, with two rows of shadow outside; a white line inside it)
    lay(fb, &TAB_BODY, 0, r.inset(2, BODY_TOP, 4, 4));
}

/// Which of XP's message box icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageIcon {
    Error,
    Warning,
    Question,
    Information,
}

const MSG_ERROR: crate::art::Pic = crate::art::pic_exactly::<{ 32 * 32 * 4 }>("xp/msgbox-error", crate::art::Look::WinXp);
const MSG_WARNING: crate::art::Pic = crate::art::pic_exactly::<{ 32 * 32 * 4 }>("xp/msgbox-warning", crate::art::Look::WinXp);
const MSG_QUESTION: crate::art::Pic = crate::art::pic_exactly::<{ 32 * 32 * 4 }>("xp/msgbox-question", crate::art::Look::WinXp);
const MSG_INFORMATION: crate::art::Pic = crate::art::pic_exactly::<{ 32 * 32 * 4 }>("xp/msgbox-information", crate::art::Look::WinXp);

/// XP's own 32-pixel message box icon `which` (user32.dll's, with its soft edges).
pub fn message_icon(which: MessageIcon) -> Icon {
    let bytes = match which {
        MessageIcon::Error => MSG_ERROR,
        MessageIcon::Warning => MSG_WARNING,
        MessageIcon::Question => MSG_QUESTION,
        MessageIcon::Information => MSG_INFORMATION,
    };
    crate::luna::icon_of(bytes, 32)
}

/// The warning picture of a question or message box at (x, y): the look's own in the classic looks
/// (and their 16 and 256 colours), XP's own under the XP style.
pub fn draw_warning(fb: &mut Framebuffer, theme: &crate::theme::Theme, x: i32, y: i32) {
    if theme.colors.luna {
        fb.draw_icon(&message_icon(MessageIcon::Warning), x, y);
    } else {
        crate::colors16::draw_picture(fb, theme, &crate::icons::WARNING.icon(), x, y);
    }
}

/// XP's own picture for a classic program picture (`icon`: Calculator's, Minesweeper's or
/// Solitaire's in any classic look, 16 or 32), the same size: the caption, the taskbar and Alt+Tab
/// under the XP style show XP's calc.exe, winmine.exe and sol.exe icons. `None`: not one of them.
pub fn program_icon(icon: &Icon) -> Option<Icon> {
    use crate::theme::Era;
    use crate::xp_icons::XpIcon;
    let n = icon.width;
    if icon.height != n || !(n == 16 || n == 32) {
        return None;
    }
    let eras = [Era::Win95, Era::Win98, Era::Win2000];
    let which = if eras.iter().any(|&e| crate::calculator::art::icon(e, n).pixels == icon.pixels) {
        XpIcon::Calculator
    } else if eras.iter().any(|&e| crate::minefield::art::icon(e, n).pixels == icon.pixels) {
        XpIcon::Minesweeper
    } else if eras.iter().any(|&e| crate::solitaire::art::icon(e, n).pixels == icon.pixels) {
        XpIcon::Solitaire
    // Since 2026-12-03 also Notepad's, Paint's and Outlook Express's window pictures (XP's
    // notepad.exe, mspaint.exe and msimn.exe icons).
    } else if crate::notepad::window_icon(n).pixels == icon.pixels || crate::notepad::icon(n).pixels == icon.pixels {
        XpIcon::Notepad
    } else if crate::paint_app::art::window_icon(n).pixels == icon.pixels || crate::paint_app::art::icon(n).pixels == icon.pixels {
        XpIcon::Paint
    } else if crate::mail::icon(n).pixels == icon.pixels {
        XpIcon::OutlookExpress
    } else {
        return None;
    };
    Some(crate::xp_icons::icon(which, n))
}

#[cfg(test)]
mod tests {
    /// The three programs' classic pictures become XP's; anything else stays.
    #[test]
    fn the_programs_get_xps_icons() {
        use crate::theme::Era;
        use crate::xp_icons::{XpIcon, icon};
        for n in [16, 32] {
            assert_eq!(program_icon(&crate::calculator::art::icon(Era::Win2000, n)).map(|i| i.pixels), Some(icon(XpIcon::Calculator, n).pixels));
            assert_eq!(program_icon(&crate::minefield::art::icon(Era::Win95, n)).map(|i| i.pixels), Some(icon(XpIcon::Minesweeper, n).pixels));
            assert_eq!(program_icon(&crate::solitaire::art::icon(Era::Win98, n)).map(|i| i.pixels), Some(icon(XpIcon::Solitaire, n).pixels));
            assert_eq!(program_icon(&crate::notepad::window_icon(n)).map(|i| i.pixels), Some(icon(XpIcon::Notepad, n).pixels));
            assert_eq!(program_icon(&crate::paint_app::art::window_icon(n)).map(|i| i.pixels), Some(icon(XpIcon::Paint, n).pixels));
            assert_eq!(program_icon(&crate::mail::icon(n)).map(|i| i.pixels), Some(icon(XpIcon::OutlookExpress, n).pixels));
        }
        assert!(program_icon(&icon(XpIcon::Folder, 16)).is_none());
    }

    use super::*;

    /// Every row's picture holds its states whole.
    #[test]
    fn every_row_holds_its_states() {
        for row in TABLE {
            let p = row.picture();
            assert_eq!(p.width, row.width, "{}", row.name);
            assert_eq!(p.height % row.states, 0, "{}", row.name);
        }
        assert_eq!(PUSH_BUTTON.picture().height, 115);
        assert_eq!(CHECK_BOX.picture().height, 12 * 13);
    }

    /// The hot state follows the pointer only while a window paints with it.
    #[test]
    fn the_pointer_makes_a_control_hot() {
        let r = Rect::new(10, 10, 20, 10);
        assert_eq!(state_of(r, false, true), State::Normal);
        with_hot(Some((12, 12)), || {
            assert_eq!(state_of(r, false, true), State::Hot);
            assert_eq!(state_of(r, true, true), State::Pressed);
            assert_eq!(state_of(r, false, false), State::Disabled);
            assert_eq!(state_of(Rect::new(40, 40, 5, 5), false, true), State::Normal);
        });
        assert_eq!(state_of(r, false, true), State::Normal);
    }

    /// The page's body runs from FCFCFE at its top to F4F3EE at its bottom.
    #[test]
    fn the_page_body_is_the_measured_gradient() {
        let mut fb = Framebuffer::new(100, 380, 0xFFEC_E9D8);
        page(&mut fb, Rect::new(0, 0, 100, 380));
        assert_eq!(fb.get(50, 3) & 0xFF_FFFF, 0xFC_FCFE);
        assert_eq!(fb.get(50, 375) & 0xFF_FFFF, 0xF4_F3EE);
        assert_eq!(fb.get(0, 100) & 0xFF_FFFF, 0x91_9B9C, "the pane's edge");
    }
}
