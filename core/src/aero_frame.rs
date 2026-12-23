//! Windows Vista's and Windows 7's Aero window frame for Bevel95's own
//! programs, drawn by code from measurements (lot 5, 2026-12-16).
//!
//! Where the numbers come from. The owner's Vista SP2 x64 and Windows 7
//! Ultimate SP1 x64 ISOs were read read-only (SHA-256 identical before and
//! after): the UDF tree, `sources/install.wim` and its LZX resources were
//! decoded by the pure-Python reader in `tools/dev/extract-era-assets.py`,
//! and `Windows/Resources/Themes/aero/aero.msstyles` was measured as a PE
//! resource file. Its Window (Basic, no DWM) parts measure, in both eras:
//! the caption picture 66x58 (two states of 29 rows; Vista IMAGE 813,
//! Windows 7 IMAGE 934), the frame's left and right pictures 8 wide
//! (Vista 820/821, 7 941/942), the bottom picture 5x6 tiled (Vista 819,
//! 7 940) and the caption glyphs 13 square in eight states (Vista 816,
//! 7 937). The DWM atlas is STREAM 850 on Vista and STREAM 971
//! (1357x780) on Windows 7. The frame's thickness (8 each side and below,
//! 30 rows above the client) and Windows 7's close button (49x21, 6 from
//! the right) were measured earlier on the contributor's Windows 7 VM
//! (`aero_controls::BORDER`/`TOP`/`close_button`, docs/theme-spec.md).
//!
//! PROVISIONAL, and marked as such wherever used: Vista's caption buttons
//! (minimize/maximize 28x19, close 45x19) and Windows 7's minimize and
//! maximize widths (29x21) were not measured on a running Vista/7 desktop
//! in this lot -- the DWM atlas's ATLASRECT table in the theme's VARIANT
//! resource was located but not decoded, and the aero.msstyles resources
//! themselves decoded without their WIM SHA-1 matching (the reader is
//! exact on most resources; see the extractor), so no pixel of them is
//! copied or trusted here. The glass is therefore simulated by code: a
//! vertical gradient of the colorization colour with the frame's dark and
//! light edge lines, never a Microsoft picture. The title is Segoe UI
//! 9 pt black on a white glow, as `aero_controls::frame` draws it for
//! property sheets.
//!
//! The window host (`bevel_winkit::kit`) composes this frame since lot 6
//! (2026-12-16): the classic picture is displaced by `displacement`
//! (sideways as well as down -- the Aero border is 8, the classic frame
//! 3 or 4), `compose` paints the frame over it, and the caption's clicks
//! are handed to the form at its classic caption (`classic_point`), as
//! the Luna composition does under XP. Maximized, the sides and bottom
//! add nothing (DWM puts them past the screen's edges) and the buttons
//! sit flush with the right edge; only the taller caption displaces the
//! contents. The glass is opaque simulated colour: the host does not
//! capture what is behind the window, so Aero transparency and the
//! round top corners are not reproduced (the window's corners are
//! square), and nothing here has run on real Windows yet.

use crate::era_icons::PackIcons;
use crate::fb::{Framebuffer, Icon, Rect};

/// The caption/frame pack pictures the extractor cuts from the person's
/// own aero.msstyles (Athrio, 2026-12-23: the adapted Vista/7 windows'
/// essential buttons were code-drawn and used nothing from the ISO).
/// DWMWindow parts in the theme's STREAM atlas, cropped by ATLASRECT;
/// `basic-*` are the Window (Basic) parts' IMAGE pictures. Without the
/// pack the code-drawn buttons stand -- the documented reduced mode,
/// never presented as the era's own.
pub const CAPTION_NAMES: [&str; 33] = [
    "caption/button-active", "caption/button-inactive",
    "caption/button-active-end", "caption/button-inactive-end",
    "caption/close-active", "caption/close-inactive",
    "caption/close-alone-active", "caption/close-alone-inactive",
    "caption/close-glow", "caption/button-glow",
    "caption/glyph-close", "caption/glyph-help", "caption/glyph-maximize",
    "caption/glyph-minimize", "caption/glyph-restore",
    "caption/frame-left", "caption/frame-right", "caption/frame-bottom",
    "caption/frame-top",
    "caption/basic-caption", "caption/basic-frame-left",
    "caption/basic-frame-right", "caption/basic-frame-bottom",
    "caption/basic-minimize", "caption/basic-glyph-minimize",
    "caption/basic-maximize", "caption/basic-glyph-maximize",
    "caption/basic-close", "caption/basic-glyph-close",
    "caption/basic-restore", "caption/basic-glyph-restore",
    "caption/basic-help", "caption/basic-glyph-help",
];

/// This process's caption pack pictures, by era, as the host loaded them
/// from the person's pack (verified against the manifest), refilled when
/// a pack is built or the look changes -- a fresh extraction is used at
/// once, no restart (the desktop pack's arrangement, `era_icons`).
static CAPTION_PACK: std::sync::Mutex<Option<(Era, PackIcons)>> =
    std::sync::Mutex::new(None);

/// Hands the process the caption pack pictures of `era` (empty: the
/// reduced no-pack mode, code-drawn buttons stand).
pub fn set_caption_pack(era: Era, icons: PackIcons) {
    if let Ok(mut guard) = CAPTION_PACK.lock() {
        *guard = Some((era, icons));
    }
}

/// The loaded caption pack for `era`, if it holds the button pictures.
pub fn caption_pack(era: Era) -> Option<PackIcons> {
    let guard = CAPTION_PACK.lock().ok()?;
    let (loaded, icons) = guard.as_ref()?;
    (*loaded == era && icons.contains_key("caption/close-alone-active"))
        .then(|| icons.clone())
}

/// Which era's frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Era {
    Vista,
    Seven,
}

/// A caption button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// A dialog's "?" (context help), left of Close as on Vista/7.
    Help,
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// The frame's thickness left, right and below, at 96 DPI (measured on the
/// contributor's Windows 7 VM; the msstyles frame pictures are 8 wide in
/// both eras).
pub const BORDER: i32 = 8;
/// The rows above the client (frame and caption), at 96 DPI (measured as
/// above; the Basic caption picture's state is 29 rows in both eras).
pub const TOP: i32 = 30;
/// The Basic caption picture's height a state (66x58, two states, measured
/// in both ISOs' aero.msstyles).
pub const BASIC_CAPTION_H: i32 = 29;
/// The caption glyphs' size (13 square, eight states, measured as above).
pub const GLYPH: i32 = 13;
/// The title's place: after the 16-pixel icon at (8, 7), ink from x 29,
/// capitals on rows 10 to 18 (measured on the contributor's VM).
pub const TITLE_X: i32 = 29;
pub const TITLE_Y: i32 = 7;
pub const ICON_AT: (i32, i32) = (8, 7);

impl Era {
    /// A caption button's size: Windows 7's close is measured (49x21);
    /// the rest is PROVISIONAL (see the module note).
    pub const fn button_size(self, button: Button) -> (i32, i32) {
        match (self, button) {
            (Era::Seven, Button::Close) => (49, 21),
            (Era::Seven, _) => (29, 21),
            (Era::Vista, Button::Close) => (44, 19),
            (Era::Vista, _) => (26, 19),
        }
    }

    /// The close button's distance from the window's right edge: 6 on
    /// Windows 7 (measured); Vista's is PROVISIONAL.
    pub const fn close_right(self) -> i32 {
        match self {
            Era::Seven => 6,
            Era::Vista => 6,
        }
    }
}

/// The client inside a window `w` x `h`.
pub const fn client(w: i32, h: i32) -> Rect {
    Rect::new(BORDER, TOP, w - 2 * BORDER, h - TOP - BORDER)
}

/// The caption buttons of a window `width` wide, left to right, for the
/// buttons present (`minimize`, `maximize`/`restore`, always close).
/// Buttons touch each other, as DWM lays them.
pub fn buttons(era: Era, width: i32, minimize: bool, maximize: Option<Button>) -> Vec<(Button, Rect)> {
    let mut present: Vec<Button> = Vec::new();
    if minimize {
        present.push(Button::Minimize);
    }
    if let Some(b) = maximize {
        present.push(b);
    }
    present.push(Button::Close);
    let total: i32 = present.iter().map(|b| era.button_size(*b).0).sum();
    let mut x = width - era.close_right() - total;
    present
        .into_iter()
        .map(|b| {
            let (w, h) = era.button_size(b);
            let r = Rect::new(x, 0, w, h);
            x += w;
            (b, r)
        })
        .collect()
}

/// The caption button at `(x, y)` in a window `width` wide, if any.
pub fn button_at(era: Era, width: i32, minimize: bool, maximize: Option<Button>, x: i32, y: i32) -> Option<Button> {
    buttons(era, width, minimize, maximize).into_iter().find(|(_, r)| r.contains(x, y)).map(|(b, _)| b)
}

/// Whether `(x, y)` is on the caption (for dragging) in a window `width`
/// wide: the rows above the client, outside the caption buttons.
pub fn in_caption(era: Era, width: i32, minimize: bool, maximize: Option<Button>, x: i32, y: i32) -> bool {
    y >= 0 && y < TOP && button_at(era, width, minimize, maximize, x, y).is_none()
}

/// One caption button as it shows: where it sits, whether it can be
/// pressed, and whether it is held down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedButton {
    pub button: Button,
    pub rect: Rect,
    pub enabled: bool,
    pub pressed: bool,
}

/// The caption buttons `present` (left to right) in a window `width`
/// wide, touching each other, close last; maximized, they sit flush
/// with the right edge (DWM puts the frame past it), else `close_right`
/// inside it.
pub fn place_buttons(era: Era, width: i32, present: &[Button], maximized: bool) -> Vec<(Button, Rect)> {
    let total: i32 = present.iter().map(|b| era.button_size(*b).0).sum();
    let right = if maximized { 0 } else { era.close_right() };
    let mut x = width - right - total;
    present
        .iter()
        .map(|&b| {
            let (w, h) = era.button_size(b);
            let r = Rect::new(x, 0, w, h);
            x += w;
            (b, r)
        })
        .collect()
}

// --- Composing the frame round a classic picture (lot 6) ---
//
// Every own window's contents are laid out for the classic frame
// (`window`: 3 pixels fixed, 4 sizable, none maximized, an 18-row
// caption, the contents from row 22/23/19). The Aero frame is wider
// (8) and its caption taller (30 rows above the client), so the
// classic picture is displaced sideways and down and the frame drawn
// over its edges: the classic caption and frame are covered, the
// contents (menu bar included) untouched, exactly as Luna does under
// XP with a vertical displacement only. Maximized, DWM puts the
// sides and bottom past the screen's edges, so only the caption
// displaces.

/// How far the classic picture moves inside the Aero window for a
/// frame of `kind`: (sideways, down, extra rows below it). Fixed:
/// 8-3 each side and below, 30-22 above the contents. Sizable: 8-4,
/// 30-23. Maximized: no sides or bottom, 30-19.
pub const fn displacement(kind: crate::luna::Kind) -> (i32, i32, i32) {
    use crate::luna::Kind;
    match kind {
        Kind::Fixed => (BORDER - 3, TOP - 22, BORDER - 3),
        Kind::Sizable => (BORDER - 4, TOP - 23, BORDER - 4),
        Kind::Maximized => (0, TOP - 19, 0),
    }
}

/// The Aero window's size round a classic picture of `size`.
pub const fn outer_size(kind: crate::luna::Kind, size: (i32, i32)) -> (i32, i32) {
    let (dx, dy, bottom) = displacement(kind);
    (size.0 + 2 * dx, size.1 + dy + bottom)
}

/// The client inside the Aero window round a classic picture of
/// `size`: where the classic contents show (the menu bar's row
/// included), the glass everywhere else.
pub const fn composed_client(kind: crate::luna::Kind, size: (i32, i32)) -> Rect {
    let (w, h) = outer_size(kind, size);
    match kind {
        crate::luna::Kind::Maximized => Rect::new(0, TOP, w, h - TOP),
        _ => client(w, h),
    }
}

/// The classic button a caption button answers for, and back: a
/// maximized window's Maximize is Restore.
fn classic_button(button: Button) -> crate::window::TitleButton {
    use crate::window::TitleButton;
    match button {
        Button::Help => TitleButton::Help,
        Button::Minimize => TitleButton::Minimize,
        Button::Maximize | Button::Restore => TitleButton::Maximize,
        Button::Close => TitleButton::Close,
    }
}

/// The caption buttons a classic frame record shows, as Aero places
/// them in the composed window.
pub fn record_buttons(era: Era, rec: &crate::luna::Record) -> Vec<PlacedButton> {
    let maximized = rec.kind == crate::luna::Kind::Maximized;
    let present: Vec<Button> = rec
        .buttons
        .iter()
        .map(|b| match b.button {
            crate::window::TitleButton::Help => Button::Help,
            crate::window::TitleButton::Minimize => Button::Minimize,
            crate::window::TitleButton::Maximize if maximized => Button::Restore,
            crate::window::TitleButton::Maximize => Button::Maximize,
            crate::window::TitleButton::Close => Button::Close,
        })
        .collect();
    let width = outer_size(rec.kind, rec.size).0;
    place_buttons(era, width, &present, maximized)
        .into_iter()
        .zip(&rec.buttons)
        .map(|((button, rect), classic)| PlacedButton { button, rect, enabled: classic.enabled, pressed: classic.pressed })
        .collect()
}

/// The caption button under `(x, y)` of the composed window, if any
/// (a disabled one still answers: it is not caption to drag by).
pub fn record_button_at(era: Era, rec: &crate::luna::Record, x: i32, y: i32) -> Option<PlacedButton> {
    record_buttons(era, rec).into_iter().find(|b| b.rect.contains(x, y))
}

/// Whether `(x, y)` of the composed window is on the caption (for
/// dragging): the rows above the client, outside the buttons.
pub fn record_in_caption(era: Era, rec: &crate::luna::Record, x: i32, y: i32) -> bool {
    y >= 0 && y < TOP && record_button_at(era, rec, x, y).is_none()
}

/// Where a point `(x, y)` of the composed window that lies in the Aero
/// caption goes for the form to handle as a press on its own classic
/// caption: a button's classic middle for an Aero button, the classic
/// icon's middle for the Aero icon (the system menu), else the same
/// column (un-displaced) on the classic caption's middle row, kept
/// left of the classic buttons (dragging, the double click that
/// maximizes or restores).
pub fn classic_point(era: Era, rec: &crate::luna::Record, x: i32, y: i32) -> (i32, i32) {
    if let Some(b) = record_button_at(era, rec, x, y)
        && let Some(classic) = rec.buttons.iter().find(|c| c.button == classic_button(b.button))
    {
        return (classic.rect.x + classic.rect.w / 2, classic.rect.y + classic.rect.h / 2);
    }
    let (dx, _, _) = displacement(rec.kind);
    let f = rec.kind.frame();
    if rec.icon.is_some() && (ICON_AT.0..ICON_AT.0 + 16).contains(&x) && (ICON_AT.1..ICON_AT.1 + 16).contains(&y) {
        return (f + 10, f + 9);
    }
    let right = rec.buttons.iter().map(|b| b.rect.x).min().unwrap_or(rec.size.0 - f) - 3;
    ((x - dx).clamp(f, right.max(f)), f + 9)
}

/// Composes the Aero window round the classic picture `classic` (what
/// the form painted, `rec` describing its frame): the picture
/// displaced, the glass frame, icon, title and buttons over its
/// edges, `hot` under the pointer and `held` pressed (the record's
/// own pressed state counts too).
pub fn compose(
    classic: &Framebuffer,
    rec: &crate::luna::Record,
    era: Era,
    hot: Option<Button>,
    held: Option<Button>,
    glass: u32,
) -> Framebuffer {
    let (dx, dy, _) = displacement(rec.kind);
    let (w, h) = outer_size(rec.kind, rec.size);
    let mut fb = Framebuffer::new(w.max(1), h.max(1), 0);
    fb.blit(classic, dx, dy);
    let placed: Vec<PlacedButton> = record_buttons(era, rec)
        .into_iter()
        .map(|b| PlacedButton { pressed: b.pressed || held == Some(b.button), ..b })
        .collect();
    paint_placed(&mut fb, era, &rec.title, rec.icon.as_ref(), rec.active, &placed, hot, glass, composed_client(rec.kind, rec.size));
    fb
}

/// `compose` with real glass (lot 12): the frame is the backdrop
/// behind the window, blurred and colourised by `crate::glass`
/// (OpenGlass-style, our own system for our own windows), instead of
/// the opaque simulated colour. `behind` is the screen picture round
/// the window and (`x0`, `y0`) the window's top-left in it. The
/// caption buttons and title (glow at the settings' radius) paint
/// over the glass; the client is untouched.
#[allow(clippy::too_many_arguments)]
pub fn compose_glass(
    classic: &Framebuffer,
    rec: &crate::luna::Record,
    era: Era,
    hot: Option<Button>,
    held: Option<Button>,
    behind: &Framebuffer,
    at: (i32, i32),
    settings: &crate::glass::Settings,
) -> Framebuffer {
    let (dx, dy, _) = displacement(rec.kind);
    let (w, h) = outer_size(rec.kind, rec.size);
    let mut fb = Framebuffer::new(w.max(1), h.max(1), 0);
    fb.blit(classic, dx, dy);
    let inside = composed_client(rec.kind, rec.size);
    if settings.enabled {
        let glass = crate::glass::window_glass(behind, at.0, at.1, w, h, settings);
        crate::glass::lay_frame(&mut fb, &glass, inside);
    }
    let placed: Vec<PlacedButton> = record_buttons(era, rec)
        .into_iter()
        .map(|b| PlacedButton { pressed: b.pressed || held == Some(b.button), ..b })
        .collect();
    paint_placed_glass(&mut fb, era, &rec.title, rec.icon.as_ref(), rec.active, &placed, hot, settings, inside);
    fb
}

fn mix(a: u32, b: u32, num: i32, den: i32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as i32, ((b >> s) & 255) as i32);
        ((x + (y - x) * num / den.max(1)).clamp(0, 255) as u32) << s
    };
    0xFF00_0000 | ch(16) | ch(8) | ch(0)
}

/// Paints the Aero frame round the client already in `fb` (the whole
/// window): the simulated glass (a gradient of `glass`, the colorization
/// colour already made opaque by the caller), its edge lines, the icon,
/// the title on its glow and the caption buttons with `hot` under the
/// pointer and `held` pressed. Vista's glass is darker and its buttons
/// shorter; a window not in front (`active` false) is paler throughout.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    fb: &mut Framebuffer,
    era: Era,
    title: &str,
    icon: Option<&Icon>,
    active: bool,
    minimize: bool,
    maximize: Option<Button>,
    hot: Option<Button>,
    held: Option<Button>,
    glass: u32,
) {
    let placed: Vec<PlacedButton> = buttons(era, fb.width, minimize, maximize)
        .into_iter()
        .map(|(button, rect)| PlacedButton { button, rect, enabled: true, pressed: held == Some(button) })
        .collect();
    paint_placed(fb, era, title, icon, active, &placed, hot, glass, client(fb.width, fb.height));
}

/// `paint` with the buttons already placed (states included) and the
/// client rectangle given (maximized, the client reaches the sides).
#[allow(clippy::too_many_arguments)]
pub fn paint_placed(
    fb: &mut Framebuffer,
    era: Era,
    title: &str,
    icon: Option<&Icon>,
    active: bool,
    placed: &[PlacedButton],
    hot: Option<Button>,
    glass: u32,
    inside: Rect,
) {
    paint_placed_inner(fb, era, title, icon, active, placed, hot, glass, inside, None);
}

/// `paint_placed` over real glass already laid in the frame
/// (`compose_glass`): no opaque gradient, the edge lines and buttons
/// take the colourisation colour, the title glow follows the
/// settings.
#[allow(clippy::too_many_arguments)]
pub fn paint_placed_glass(
    fb: &mut Framebuffer,
    era: Era,
    title: &str,
    icon: Option<&Icon>,
    active: bool,
    placed: &[PlacedButton],
    hot: Option<Button>,
    settings: &crate::glass::Settings,
    inside: Rect,
) {
    let glass = settings.color.opaque();
    paint_placed_inner(fb, era, title, icon, active, placed, hot, glass, inside, Some(settings));
}

#[allow(clippy::too_many_arguments)]
fn paint_placed_inner(
    fb: &mut Framebuffer,
    era: Era,
    title: &str,
    icon: Option<&Icon>,
    active: bool,
    placed: &[PlacedButton],
    hot: Option<Button>,
    glass: u32,
    inside: Rect,
    real_glass: Option<&crate::glass::Settings>,
) {
    let (w, h) = (fb.width, fb.height);
    // The glass: lighter at the top, the colour itself through the
    // caption, a little darker down the sides. Vista's is the darker of
    // the two eras' at the same colour.
    let base = if active { glass } else { mix(glass, 0xFFF2_F2F2, 3, 5) };
    let top = mix(base, 0xFFFF_FFFF, if era == Era::Vista { 1 } else { 2 }, 5);
    if real_glass.is_none() {
        for y in 0..h {
            let row = if y < TOP { mix(top, base, y, TOP) } else { mix(base, 0xFF00_0000, 1, 12) };
            for x in 0..w {
                if !inside.contains(x, y) {
                    fb.set(x, y, row);
                }
            }
        }
    }
    // The frame's edge lines: a dark line outside, a light line inside it,
    // and a light line where the glass meets the client (the flyout
    // frame's measured order, `seven::flyout`).
    let dark = mix(base, 0xFF00_0000, 3, 5);
    let light = mix(base, 0xFFFF_FFFF, 4, 5);
    fb.frame(Rect::new(0, 0, w, h), dark, dark);
    fb.frame(Rect::new(1, 1, w - 2, h - 2), light, light);
    fb.frame(Rect::new(inside.x - 1, inside.y - 1, inside.w + 2, inside.h + 2), light, light);
    if let Some(icon) = icon {
        fb.draw_icon(icon, ICON_AT.0, ICON_AT.1);
    }
    // The title: black on a white glow (the glow drawn as the title in
    // white at the eight neighbouring places, then the title itself).
    let font = crate::text::segoe_caption();
    let room = placed.first().map_or(w - BORDER, |b| b.rect.x) - TITLE_X - 4;
    let mut shown = title.to_string();
    while font.measure(&shown) > room && shown.len() > 1 {
        shown.pop();
    }
    let glow = real_glass.map_or(1, |s| i32::from(s.glow.min(3)));
    for dy in -glow..=glow {
        for dx in -glow..=glow {
            if dx != 0 || dy != 0 {
                font.draw(fb, TITLE_X + dx, TITLE_Y + dy, &shown, 0xFFFF_FFFF);
            }
        }
    }
    font.draw(fb, TITLE_X, TITLE_Y, &shown, if active { 0xFF00_0000 } else { 0xFF43_4E54 });
    // The era's own caption pictures when the pack stands (Athrio,
    // 2026-12-23): DWMWindow button/glyph/glow bitmaps cut from the
    // person's aero.msstyles, states normal/hot/pressed/disabled, the
    // inactive set when the window is not in front. Without the pack
    // the code-drawn buttons below stand -- reduced mode, named as such.
    if let Some(pack) = caption_pack(era) {
        paint_pack_frame(fb, &pack, active, inside);
        for (i, b) in placed.iter().enumerate() {
            let alone = placed.len() == 1;
            let end = b.button != Button::Close
                && placed.get(i + 1).is_some_and(|n| n.button == Button::Close);
            paint_pack_button(fb, &pack, b, active, hot == Some(b.button) && b.enabled, alone, end);
        }
        return;
    }
    for b in placed {
        paint_button(fb, b, active, hot == Some(b.button) && b.enabled, base);
    }
}

/// One pack picture laid by the theme rule (`xp::paint_part`): `states`
/// stacked, `state` shown, sizing margins (left, right, top, bottom) as
/// the theme's VARIANT table gives them. DWM atlas colours are straight.
fn lay_pack(fb: &mut Framebuffer, pack: &PackIcons, name: &str, states: i32, state: i32, margins: (i32, i32, i32, i32), r: Rect) {
    if let Some(pic) = pack.get(name) {
        crate::xp::paint_part(fb, pic, states, state, margins, r, false);
    }
}

/// The glass frame's own edge pictures from the pack (DWMWindow
/// left/right/bottom/top), over the glass: two states, active first.
fn paint_pack_frame(fb: &mut Framebuffer, pack: &PackIcons, active: bool, inside: Rect) {
    let (w, h) = (fb.width, fb.height);
    let state = i32::from(!active);
    lay_pack(fb, pack, "caption/frame-left", 2, state, (6, 2, 0, 0),
             Rect::new(0, TOP, BORDER, (h - TOP - BORDER).max(0)));
    lay_pack(fb, pack, "caption/frame-right", 2, state, (2, 6, 0, 0),
             Rect::new(w - BORDER, TOP, BORDER, (h - TOP - BORDER).max(0)));
    lay_pack(fb, pack, "caption/frame-bottom", 2, state, (0, 0, 2, 6),
             Rect::new(0, h - BORDER, w, BORDER));
    let _ = inside;
}

/// A row of caption buttons from the pack (the property sheets' X and
/// Vista's "?", `aero_controls::frame`): alone/end variants by place.
pub fn paint_pack_buttons(
    fb: &mut Framebuffer,
    pack: &PackIcons,
    placed: &[PlacedButton],
    active: bool,
    hot: Option<Button>,
) {
    for (i, b) in placed.iter().enumerate() {
        let alone = placed.len() == 1;
        let end = b.button != Button::Close
            && placed.get(i + 1).is_some_and(|n| n.button == Button::Close);
        paint_pack_button(fb, pack, b, active, hot == Some(b.button) && b.enabled, alone, end);
    }
}

/// One caption button from the pack: the button picture (active/inactive,
/// alone/end variants), its glow while hot or held, and the era's glyph
/// centred -- all bitmaps from the person's ISO, no code-drawn glyph.
fn paint_pack_button(
    fb: &mut Framebuffer,
    pack: &PackIcons,
    placed: &PlacedButton,
    active: bool,
    hot: bool,
    alone: bool,
    end: bool,
) {
    let (button, r) = (placed.button, placed.rect);
    let state = if !placed.enabled {
        3
    } else if placed.pressed && hot {
        2
    } else if hot {
        1
    } else {
        0
    };
    if state == 1 || state == 2 {
        let glow = if button == Button::Close { "caption/close-glow" } else { "caption/button-glow" };
        lay_pack(fb, pack, glow, 1, 0, (9, 8, 8, 7),
                 Rect::new(r.x - 9, r.y - 8, r.w + 18, r.h + 15));
    }
    let name = match (button, active, alone, end) {
        (Button::Close, true, true, _) => "caption/close-alone-active",
        (Button::Close, false, true, _) => "caption/close-alone-inactive",
        (Button::Close, true, false, _) => "caption/close-active",
        (Button::Close, false, false, _) => "caption/close-inactive",
        (_, true, _, true) => "caption/button-active-end",
        (_, false, _, true) => "caption/button-inactive-end",
        (_, true, _, false) => "caption/button-active",
        (_, false, _, false) => "caption/button-inactive",
    };
    let margins = if button == Button::Close { (20, 20, 6, 8) } else { (12, 12, 6, 8) };
    // The atlas picture keeps a padding column each side and a row below
    // the button bounds (measured on 7's close, `aero_controls::close_x`):
    // laid a pixel wider each way, clipped by the window's top line.
    lay_pack(fb, pack, name, 4, state, margins, Rect::new(r.x - 1, r.y, r.w + 2, r.h + 1));
    let glyph = match button {
        Button::Help => "caption/glyph-help",
        Button::Minimize => "caption/glyph-minimize",
        Button::Maximize => "caption/glyph-maximize",
        Button::Restore => "caption/glyph-restore",
        Button::Close => "caption/glyph-close",
    };
    if let Some(pic) = pack.get(glyph) {
        let gh = pic.height / 4;
        let at = Rect::new(r.x + (r.w - pic.width) / 2, r.y + (r.h - gh) / 2, pic.width, gh);
        crate::xp::paint_part(fb, pic, 4, state, (0, 0, 0, 0), at, false);
    }
}

/// One caption button: a glassy plate (red for a hot or held close; a
/// disabled one, a fixed window's Maximize, paler with a gray glyph),
/// its edge lines and its glyph drawn by code at the measured
/// 13-pixel size.
fn paint_button(fb: &mut Framebuffer, placed: &PlacedButton, active: bool, hot: bool, glass: u32) {
    let (button, r, held) = (placed.button, placed.rect, placed.pressed);
    let face = match (button, hot || held) {
        _ if !placed.enabled => mix(glass, 0xFFF2_F2F2, 1, 2),
        (Button::Close, true) if held => 0xFFB4_2A1E,
        (Button::Close, true) => 0xFFD8_4632,
        (_, true) if held => mix(glass, 0xFF00_0000, 1, 4),
        (_, true) => mix(glass, 0xFFFF_FFFF, 1, 3),
        _ if active => mix(glass, 0xFFFF_FFFF, 1, 6),
        _ => mix(glass, 0xFFFF_FFFF, 2, 5),
    };
    for y in r.y..r.bottom() {
        let row = mix(mix(face, 0xFFFF_FFFF, 1, 4), face, y - r.y, r.h.max(1));
        fb.hline(r.x, y, r.w, row);
    }
    let edge = mix(face, 0xFF00_0000, 2, 5);
    fb.frame(r, edge, edge);
    let ink = if !placed.enabled {
        0xFF8A_8A8A
    } else if button == Button::Close && (hot || held) {
        0xFFFF_FFFF
    } else {
        0xFF1A_1A1A
    };
    let (gx, gy) = (r.x + (r.w - GLYPH) / 2, r.y + (r.h - GLYPH) / 2);
    match button {
        Button::Help => {
            let font = crate::text::segoe_caption();
            font.draw(fb, r.x + (r.w - font.measure("?")) / 2, gy, "?", ink);
        }
        Button::Minimize => {
            fb.fill(Rect::new(gx + 1, gy + GLYPH - 4, GLYPH - 2, 3), ink);
        }
        Button::Maximize => {
            fb.frame(Rect::new(gx + 1, gy + 1, GLYPH - 2, GLYPH - 2), ink, ink);
            fb.hline(gx + 1, gy + 2, GLYPH - 2, ink);
            fb.hline(gx + 1, gy + 3, GLYPH - 2, ink);
        }
        Button::Restore => {
            fb.frame(Rect::new(gx + 4, gy + 1, GLYPH - 5, GLYPH - 5), ink, ink);
            fb.hline(gx + 4, gy + 2, GLYPH - 5, ink);
            fb.frame(Rect::new(gx + 1, gy + 4, GLYPH - 5, GLYPH - 5), ink, ink);
            fb.hline(gx + 1, gy + 5, GLYPH - 5, ink);
        }
        Button::Close => {
            for i in 0..GLYPH - 2 {
                for d in 0..2 {
                    fb.set(gx + 1 + i, gy + 1 + i + d - 1, ink);
                    fb.set(gx + GLYPH - 2 - i, gy + 1 + i + d - 1, ink);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The measured geometry, pinned as Luna's was: the frame's thickness
    /// and Windows 7's close button from the contributor's VM, the Basic
    /// caption and glyph sizes from both ISOs' aero.msstyles (2026-12-16).
    #[test]
    fn aero_geometry_matches_the_measurements() {
        assert_eq!((BORDER, TOP), (8, 30));
        assert_eq!(BASIC_CAPTION_H, 29);
        assert_eq!(GLYPH, 13);
        assert_eq!(Era::Seven.button_size(Button::Close), (49, 21));
        assert_eq!(Era::Seven.close_right(), 6);
        assert_eq!(client(414, 461), Rect::new(8, 30, 398, 423));
        let all = buttons(Era::Seven, 414, true, Some(Button::Maximize));
        assert_eq!(all.last().unwrap().1, Rect::new(414 - 55, 0, 49, 21));
        // The buttons touch, left to right, close last.
        for pair in all.windows(2) {
            assert_eq!(pair[0].1.right(), pair[1].1.x);
        }
        assert_eq!(all[0].0, Button::Minimize);
        // Vista's buttons are the shorter ones (PROVISIONAL sizes).
        assert_eq!(Era::Vista.button_size(Button::Close).1, 19);
        assert!(Era::Vista.button_size(Button::Close).0 < Era::Seven.button_size(Button::Close).0);
    }

    /// Pack caption art (Athrio, 2026-12-23): with the era's bitmaps
    /// loaded, the buttons paint from them (state by hot/pressed/
    /// disabled, inactive set behind), not from code-drawn glyphs.
    #[test]
    fn pack_caption_bitmaps_paint_the_buttons() {
        let strip = |colour: u32, w: i32, h: i32| Icon {
            width: w,
            height: h * 4,
            pixels: (0..4)
                .flat_map(|s| vec![colour | (s as u32) << 8; (w * h) as usize])
                .collect(),
        };
        let mut pack = PackIcons::new();
        pack.insert("caption/close-alone-active".into(), strip(0xFFAA_0000, 51, 22));
        pack.insert("caption/close-active".into(), strip(0xFFAA_0000, 51, 22));
        pack.insert("caption/close-inactive".into(), strip(0xFF00_AA00, 51, 22));
        pack.insert("caption/button-active".into(), strip(0xFF00_00AA, 31, 22));
        pack.insert("caption/button-active-end".into(), strip(0xFF00_00AA, 31, 22));
        pack.insert("caption/glyph-close".into(), strip(0xFFFF_FFFF, 13, 14));
        pack.insert("caption/glyph-minimize".into(), strip(0xFFFF_FFFF, 14, 14));
        pack.insert("caption/glyph-maximize".into(), strip(0xFFFF_FFFF, 16, 14));
        set_caption_pack(Era::Seven, pack);
        let mut fb = Framebuffer::new(320, 200, 0xFFFF_FFFF);
        paint(&mut fb, Era::Seven, "Untitled", None, true, true, Some(Button::Maximize), Some(Button::Close), None, 0xFF6B_B8FC);
        let close = buttons(Era::Seven, 320, true, Some(Button::Maximize)).last().unwrap().1;
        // Hot close: state 1 of the pack picture (red with the state mark).
        assert_eq!(fb.get(close.x + 2, close.y + 2) & 0xFF_FF00, 0xAA_0100);
        // Behind: the inactive picture stands.
        paint(&mut fb, Era::Seven, "Untitled", None, false, true, Some(Button::Maximize), None, None, 0xFF6B_B8FC);
        assert_eq!(fb.get(close.x + 2, close.y + 2) & 0xFF_FF00, 0x00_AA00);
        set_caption_pack(Era::Seven, PackIcons::new());
        assert!(caption_pack(Era::Seven).is_none(), "empty pack is reduced mode");
    }

    #[test]
    fn hit_testing_follows_the_buttons() {
        let all = buttons(Era::Seven, 400, true, Some(Button::Restore));
        for (button, r) in &all {
            assert_eq!(button_at(Era::Seven, 400, true, Some(Button::Restore), r.x + r.w / 2, r.y + r.h / 2), Some(*button));
            assert!(!in_caption(Era::Seven, 400, true, Some(Button::Restore), r.x + 1, r.y + 1));
        }
        assert!(in_caption(Era::Seven, 400, true, Some(Button::Restore), 100, 10));
        assert!(!in_caption(Era::Seven, 400, true, Some(Button::Restore), 100, TOP));
        // Close alone sits where the measured sheet's X sits.
        assert_eq!(buttons(Era::Seven, 414, false, None), vec![(Button::Close, Rect::new(359, 0, 49, 21))]);
    }

    #[test]
    fn painting_draws_glass_title_and_a_red_hot_close() {
        let mut fb = Framebuffer::new(320, 200, 0xFFFF_FFFF);
        paint(&mut fb, Era::Seven, "Untitled", None, true, true, Some(Button::Maximize), None, None, 0xFF6B_B8FC);
        // The client is untouched, the caption is glass, not white.
        assert_eq!(fb.get(160, 100), 0xFFFF_FFFF);
        assert_ne!(fb.get(160, 15), 0xFFFF_FFFF);
        let close = buttons(Era::Seven, 320, true, Some(Button::Maximize)).last().unwrap().1;
        let cold = fb.get(close.x + 2, close.y + 2);
        paint(&mut fb, Era::Seven, "Untitled", None, true, true, Some(Button::Maximize), Some(Button::Close), None, 0xFF6B_B8FC);
        let hot = fb.get(close.x + 2, close.y + 2);
        assert_ne!(cold, hot);
        assert!((hot >> 16) & 255 > (hot >> 8) & 255, "a hot close is red: {hot:08X}");
        // Vista paints too, and a window behind is paler than one in front.
        let mut vista = Framebuffer::new(320, 200, 0xFFFF_FFFF);
        paint(&mut vista, Era::Vista, "Untitled", None, false, true, Some(Button::Maximize), None, None, 0xFF6B_B8FC);
        assert_ne!(vista.get(160, 15), fb.get(160, 15));
    }

    /// The composition (lot 6): the classic picture displaced sideways
    /// and down so its contents land inside the Aero client, by frame
    /// kind; maximized only the caption displaces and the buttons sit
    /// flush with the right edge.
    #[test]
    fn composition_displaces_the_classic_picture() {
        use crate::luna::Kind;
        assert_eq!(displacement(Kind::Fixed), (5, 8, 5));
        assert_eq!(displacement(Kind::Sizable), (4, 7, 4));
        assert_eq!(displacement(Kind::Maximized), (0, 11, 0));
        assert_eq!(outer_size(Kind::Fixed, (400, 300)), (410, 313));
        assert_eq!(outer_size(Kind::Sizable, (400, 300)), (408, 311));
        assert_eq!(outer_size(Kind::Maximized, (400, 300)), (400, 311));
        // The classic contents (from row 22/23/19, frame 3/4/0) land
        // exactly inside the composed client.
        assert_eq!(composed_client(Kind::Fixed, (400, 300)), Rect::new(8, 30, 394, 275));
        assert_eq!(composed_client(Kind::Sizable, (400, 300)), Rect::new(8, 30, 392, 273));
        assert_eq!(composed_client(Kind::Maximized, (400, 300)), Rect::new(0, 30, 400, 281));
        for (kind, frame, contents_y) in [(Kind::Fixed, 3, 22), (Kind::Sizable, 4, 23), (Kind::Maximized, 0, 19)] {
            let (dx, dy, _) = displacement(kind);
            let inside = composed_client(kind, (400, 300));
            assert_eq!((dx + frame, dy + contents_y), (inside.x, inside.y), "{kind:?}");
        }
        // Maximized buttons flush right; restored, close 6 inside.
        let flush = place_buttons(Era::Seven, 400, &[Button::Minimize, Button::Restore, Button::Close], true);
        assert_eq!(flush.last().unwrap().1, Rect::new(351, 0, 49, 21));
        let inset = place_buttons(Era::Seven, 400, &[Button::Minimize, Button::Maximize, Button::Close], false);
        assert_eq!(inset.last().unwrap().1, Rect::new(345, 0, 49, 21));
    }

    fn record(kind: crate::luna::Kind, buttons: Vec<crate::window::ButtonLook>) -> crate::luna::Record {
        crate::luna::Record { kind, title: "Untitled".into(), icon: None, active: true, buttons, size: (400, 300), menu_bar: None }
    }

    /// Record buttons map to Aero places (Help and a disabled Maximize
    /// included, Restore when maximized), hit-testing and the classic
    /// point a caption press is handed to the form at.
    #[test]
    fn record_buttons_and_classic_point() {
        use crate::luna::Kind;
        use crate::window::{ButtonLook, TitleButton, title_button_rect};
        let look = |button, enabled| ButtonLook { button, rect: title_button_rect(400, button), pressed: false, enabled };
        // A fixed dialog: "?" and Close.
        let dialog = record(Kind::Fixed, vec![look(TitleButton::Help, true), look(TitleButton::Close, true)]);
        let placed = record_buttons(Era::Seven, &dialog);
        assert_eq!(placed.iter().map(|b| b.button).collect::<Vec<_>>(), [Button::Help, Button::Close]);
        assert_eq!(placed[1].rect, Rect::new(410 - 55, 0, 49, 21));
        assert_eq!(placed[0].rect.right(), placed[1].rect.x);
        let help = placed[0].rect;
        assert_eq!(classic_point(Era::Seven, &dialog, help.x + 2, help.y + 2), (369, 12));
        // Caption drag: un-displaced column, classic caption's middle.
        assert!(record_in_caption(Era::Seven, &dialog, 100, 10));
        assert_eq!(classic_point(Era::Seven, &dialog, 100, 10), (95, 12));
        assert!(!record_in_caption(Era::Seven, &dialog, 100, TOP));
        // A fixed program window's Maximize is disabled, and is not
        // caption to drag by.
        let fixed = record(Kind::Fixed, vec![look(TitleButton::Minimize, true), look(TitleButton::Maximize, false), look(TitleButton::Close, true)]);
        let placed = record_buttons(Era::Vista, &fixed);
        assert!(!placed[1].enabled);
        let max = placed[1].rect;
        assert_eq!(record_button_at(Era::Vista, &fixed, max.x + 2, max.y + 2).unwrap().button, Button::Maximize);
        assert!(!record_in_caption(Era::Vista, &fixed, max.x + 2, max.y + 2));
        // Maximized: Restore, flush right, no sideways displacement.
        let maxed = record(
            Kind::Maximized,
            [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close].map(|b| look(b, true)).to_vec(),
        );
        let placed = record_buttons(Era::Seven, &maxed);
        assert_eq!(placed[1].button, Button::Restore);
        assert_eq!(placed[2].rect.right(), 400);
        assert_eq!(classic_point(Era::Seven, &maxed, 100, 10), (100, 9));
    }

    /// Composing paints glass over the classic frame and caption and
    /// leaves the contents pixel for pixel where they land.
    #[test]
    fn compose_covers_the_classic_frame_not_the_contents() {
        use crate::luna::Kind;
        use crate::window::{ButtonLook, TitleButton, title_button_rect};
        let mut classic = Framebuffer::new(400, 300, 0xFF12_3456);
        // A marker in the contents (below the classic caption).
        classic.fill(Rect::new(50, 100, 10, 10), 0xFFAB_CDEF);
        let rec = record(
            Kind::Fixed,
            [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close]
                .map(|button| ButtonLook { button, rect: title_button_rect(400, button), pressed: false, enabled: true })
                .to_vec(),
        );
        let fb = compose(&classic, &rec, Era::Seven, None, None, 0xFF6B_B8FC);
        assert_eq!((fb.width, fb.height), (410, 313));
        // Contents displaced by (5, 8), untouched.
        assert_eq!(fb.get(55, 108), 0xFFAB_CDEF);
        assert_eq!(fb.get(200, 200), 0xFF12_3456);
        // Caption and sides are glass, not the classic picture.
        assert_ne!(fb.get(200, 15), 0xFF12_3456);
        assert_ne!(fb.get(2, 200), 0xFF12_3456);
        assert_ne!(fb.get(200, 310), 0xFF12_3456);
        // A held close paints red, as a hot one does.
        let held = compose(&classic, &rec, Era::Seven, None, Some(Button::Close), 0xFF6B_B8FC);
        let close = record_buttons(Era::Seven, &rec).last().unwrap().rect;
        let p = held.get(close.x + 2, close.y + 2);
        assert!((p >> 16) & 255 > (p >> 8) & 255, "a held close is red: {p:08X}");
    }
}
