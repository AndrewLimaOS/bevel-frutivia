//! Windows XP's window frame (Luna, blue) around every Bevel95 window under the XP style (XP folder
//! windows; the owner, 2026-11-30: "Might as well do blue frame for all"). Measured on the owner's XP
//! Reference PC (`private/probes/xp-folders/notes.md`, section 1; docs/theme-spec.md, "XP window
//! frame"): the title bar is luna's FrameCaption drawn by XP's theme rule (`xp::paint_part`,
//! margins 28, 35, 9, 17), the sides and bottom FrameLeft, FrameRight and FrameBottom, the three
//! caption buttons CaptionButton and CloseButton with their 13-pixel glyphs, the title in
//! Trebuchet MS bold 13 px (white with an 0A1883 shadow one pixel down-right in front, D8E4F8
//! behind), the top corners cut by a region (rows 0 to 4 start 5, 3, 2, 1, 1 pixels in).
//!
//! **How it goes around a window.** Every window's contents are laid out for the classic frame
//! (`window`: 3 pixels for a dialog, 4 for a window that can be resized, none maximized, an
//! 18-row caption). XP's frame has the same sides and a caption 7 rows taller (26 rows inside the
//! frame where the classic one has 18 and a face row), so the window under XP is the classic
//! picture moved down `TALLER` rows with XP's frame drawn over its edges: the classic caption and
//! frame are covered, the contents are untouched. The classic painter tells what it drew (`note`,
//! read by `record`): the kind of frame, the title, the icon, in front or not, the buttons and
//! which is held. The window host (`bevel_winkit::kit`) composes the picture (`paint`), hands the
//! caption's clicks to the form at its classic caption (`classic_point`), and shapes the window
//! (`CORNER`).
//!
//! Cross-checked against the owner's XP SP3 medium itself (2026-12-16, the
//! era-pack work): luna.msstyles' BLUE bitmaps measure CaptionButton and
//! CloseButton 21x168 (21-square, eight states), FrameCaption 66x58 (29 rows a
//! state), FrameLeft/Right 5 wide, FrameBottom 10 tall, the glyphs 13 square;
//! its NORMALBLUE text gives the caption sizing margins 28,35,9,17, the title
//! shadow 10 24 131 (0A1883) one pixel down-right, and the dialog face
//! 236 233 216 (ECE9D8). All agree with the constants below. One discrepancy is
//! recorded, not acted on: the theme text's caption-button offsets (-25,5 for
//! Close, stepping 24) sit one pixel right and, for a sizable window, one row
//! up from the places measured on the Reference PC (Close at width-26, y 5
//! fixed / width-27, y 6 sizable, stepping 23); the theme offset's reference
//! point is ambiguous, so the measured places stand until a PC measurement
//! says otherwise.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::art::Look;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::window::{ButtonLook, TitleButton};

/// The rows XP's frame adds above a classic window's contents.
pub const TALLER: i32 = 7;
/// The caption's rows inside the frame (the frame's own rows above them are part of the picture).
pub const CAPTION: i32 = 26;
/// The cut top corners: the first pixel shown on rows 0 to 4 (mirrored on the right).
pub const CORNER: [i32; 5] = [5, 3, 2, 1, 1];
/// A caption button: 21 square, 2 apart, 2 inside the frame.
pub const BUTTON: i32 = 21;
const BUTTON_STEP: i32 = 23;
/// The title's ink: the shadow behind it in front, its color in front and behind.
pub const SHADOW: u32 = 0xFF0A_1883;
pub const TEXT: u32 = 0xFFFF_FFFF;
pub const TEXT_BEHIND: u32 = 0xFFD8_E4F8;

/// The kind of frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A dialog's or a program's window of fixed size: 3 pixels.
    Fixed,
    /// A window that can be resized: 4 pixels.
    Sizable,
    /// Maximized: no frame, FrameMaximized's 26-row caption.
    Maximized,
}

impl Kind {
    /// The frame's width (the same as the classic frame's).
    pub const fn frame(self) -> i32 {
        match self {
            Kind::Fixed => 3,
            Kind::Sizable => 4,
            Kind::Maximized => 0,
        }
    }

    /// The caption's rows from the window's top (the frame's top rows included): 29, 30 or 26.
    pub const fn caption_h(self) -> i32 {
        self.frame() + CAPTION
    }
}

/// What a classic frame painter drew: everything XP's frame needs to show the same window.
#[derive(Clone, Debug)]
pub struct Record {
    pub kind: Kind,
    pub title: String,
    pub icon: Option<Icon>,
    pub active: bool,
    /// The classic buttons, left to right, in the classic picture's places.
    pub buttons: Vec<ButtonLook>,
    /// The size of the picture the frame was painted over.
    pub size: (i32, i32),
    /// A program's menu bar painted under the caption (`window::paint_menu_bar`): XP draws its
    /// own, one row taller with a white row under it (the XP programs' survey, section 0).
    pub menu_bar: Option<MenuBar>,
}

/// A program's menu bar as the classic painter drew it.
#[derive(Clone, Debug)]
pub struct MenuBar {
    /// Each title, its classic box and how it shows.
    pub titles: Vec<(String, Rect, crate::window::TitleLook)>,
    pub show_keys: bool,
    pub active: bool,
}

impl Record {
    /// The rows XP's frame adds above the classic contents: the caption's 7, and one more with a
    /// menu bar (XP's is 19 rows and a white row where the classic one is 18 and a face row: a
    /// fixed program window is its contents plus 6 x 52 on XP, 6 x 44 on 2000).
    pub fn taller(&self) -> i32 {
        TALLER + i32::from(self.menu_bar.is_some())
    }
}

/// Called by `window::paint_menu_bar`: the menu bar belongs to the frame noted last.
pub(crate) fn note_menu_bar(make: impl FnOnce() -> MenuBar) {
    RECORDING.with(|r| {
        if let Some(last) = r.borrow_mut().as_mut().and_then(|l| l.last_mut()) {
            last.menu_bar = Some(make());
        }
    });
}

thread_local! {
    static RECORDING: RefCell<Option<Vec<Record>>> = const { RefCell::new(None) };
    /// XP's icons drawn at 1x while a window's painting notes them (`with_icons`): the whole size.
    static ICONS: RefCell<Option<(i32, Vec<IconNote>)>> = const { RefCell::new(None) };
}

/// An XP icon a window drew at 1x, to be laid again smoothly over the enlarged picture above size
/// 1 (`xp_drawn = upscaled`): as the XP desktop draws its own icons, XP's largest picture made the
/// box's size, never the 1x one in blocks (the owner, 2026-11-30: the folders "look like 98 ones").
#[derive(Clone, Debug)]
pub struct IconNote {
    /// The icon's box at 1x and what may be drawn (the window's 1x pixels).
    pub at: Rect,
    pub clip: Rect,
    /// What lay under the box before the icon (1x), and the icon at the box's size times the size.
    pub under: Framebuffer,
    pub big: Icon,
}

/// Runs `f` (a window's 1x painting) noting the XP icons it draws for size `whole` (a whole size
/// above 1 with `xp_drawn = upscaled`; otherwise nothing is noted).
pub fn with_icons<R>(whole: i32, f: impl FnOnce() -> R) -> (R, Vec<IconNote>) {
    if whole <= 1 || !UPSCALED.load(Ordering::Relaxed) {
        return (f(), Vec::new());
    }
    let outer = ICONS.with(|r| r.borrow_mut().replace((whole, Vec::new())));
    let out = f();
    let got = ICONS.with(|r| std::mem::replace(&mut *r.borrow_mut(), outer)).map(|n| n.1).unwrap_or_default();
    (out, got)
}

/// The whole size the icons are noted for, while a painting notes them.
pub fn noting_icons() -> Option<i32> {
    ICONS.with(|r| r.borrow().as_ref().map(|n| n.0))
}

/// Draws `icon` into `fb` at (`x`, `y`) (`fb`'s origin lies at `origin` in the window), clipped to
/// `fb`; while icons are noted, notes it with `big(n)`: the same picture made `n` square (`None`:
/// not one of XP's own, it stays enlarged with the window).
pub fn draw_xp_icon(fb: &mut Framebuffer, origin: (i32, i32), icon: &Icon, x: i32, y: i32, big: impl FnOnce(i32) -> Option<Icon>) {
    note_xp_icon(fb, origin, icon, x, y, big);
    fb.draw_icon(icon, x, y);
}

/// `draw_xp_icon`'s note alone, for a painter that draws the 1x picture its own way afterwards:
/// call it before drawing (it keeps what lies under the box).
pub fn note_xp_icon(fb: &Framebuffer, origin: (i32, i32), icon: &Icon, x: i32, y: i32, big: impl FnOnce(i32) -> Option<Icon>) {
    if let Some(whole) = noting_icons()
        && let Some(big) = big(icon.width * whole).filter(|b| b.width == icon.width * whole && b.height == icon.height * whole)
    {
        let mut under = Framebuffer::new(icon.width, icon.height, 0);
        for uy in 0..icon.height {
            for ux in 0..icon.width {
                if (0..fb.width).contains(&(x + ux)) && (0..fb.height).contains(&(y + uy)) {
                    under.set(ux, uy, fb.get(x + ux, y + uy));
                }
            }
        }
        let note = IconNote { at: Rect::new(x + origin.0, y + origin.1, icon.width, icon.height), clip: Rect::new(origin.0, origin.1, fb.width, fb.height), under, big };
        ICONS.with(|r| {
            if let Some((_, list)) = r.borrow_mut().as_mut() {
                list.push(note);
            }
        });
    }
}

/// How the caption's icon is made larger above size 1 (`luna_masters::use_folder_masters` sets it to
/// `xp_icons::bigger`; unset: the caption's icon stays enlarged with the window).
pub static CAPTION_BIGGER: std::sync::OnceLock<fn(&Icon, i32) -> Option<Icon>> = std::sync::OnceLock::new();

/// Lays the noted icons over `big` (the window's picture enlarged `whole` times; the notes moved by
/// `offset` 1x pixels): each box's 1x background enlarged in blocks, the large picture over it.
pub fn lay_icons(big: &mut Framebuffer, notes: &[IconNote], whole: i32, offset: (i32, i32)) {
    for n in notes {
        let mut patch = Framebuffer::new(n.at.w * whole, n.at.h * whole, 0);
        for y in 0..patch.height {
            for x in 0..patch.width {
                patch.set(x, y, n.under.get(x / whole, y / whole) | 0xFF00_0000);
            }
        }
        patch.draw_icon(&n.big, 0, 0);
        let clip = Rect::new((n.clip.x + offset.0) * whole, (n.clip.y + offset.1) * whole, n.clip.w * whole, n.clip.h * whole);
        let (bx, by) = ((n.at.x + offset.0) * whole, (n.at.y + offset.1) * whole);
        for y in 0..patch.height {
            for x in 0..patch.width {
                if clip.contains(bx + x, by + y) && bx + x >= 0 && by + y >= 0 && bx + x < big.width && by + y < big.height {
                    big.set(bx + x, by + y, patch.get(x, y));
                }
            }
        }
    }
}

static UPSCALED: AtomicBool = AtomicBool::new(true);

/// How XP's pictures are drawn above size 1 (`xp_drawn`): upscaled (true) or exactly, enlarged.
pub fn set_upscaled(upscaled: bool) {
    UPSCALED.store(upscaled, Ordering::Relaxed);
}

/// Runs `f` (a window's 1x painting) and gives back the frames it painted, in order.
pub fn record<R>(f: impl FnOnce() -> R) -> (R, Vec<Record>) {
    let outer = RECORDING.with(|r| r.borrow_mut().replace(Vec::new()));
    let out = f();
    let got = RECORDING.with(|r| std::mem::replace(&mut *r.borrow_mut(), outer)).unwrap_or_default();
    (out, got)
}

/// Called by the classic frame painters: what they drew, while a recording runs.
pub(crate) fn note(make: impl FnOnce() -> Record) {
    RECORDING.with(|r| {
        if let Some(list) = r.borrow_mut().as_mut() {
            list.push(make());
        }
    });
}

/// The frame that went around the whole picture of `size` (the last one painted so).
pub fn window_frame(recorded: Vec<Record>, size: (i32, i32)) -> Option<Record> {
    recorded.into_iter().rev().find(|r| r.size == size)
}

/// Where XP puts the `i`-th caption button from the right in a window `width` wide.
pub const fn button_rect(kind: Kind, width: i32, i: i32) -> Rect {
    let f = kind.frame();
    Rect::new(width - f - 2 - BUTTON - i * BUTTON_STEP, f + 2, BUTTON, BUTTON)
}

/// The buttons as XP shows them in a window `width` wide: each classic button and its place.
pub fn buttons(rec: &Record, width: i32) -> Vec<(ButtonLook, Rect)> {
    let n = rec.buttons.len() as i32;
    rec.buttons.iter().enumerate().map(|(i, b)| (*b, button_rect(rec.kind, width, n - 1 - i as i32))).collect()
}

/// The button under (x, y) of the framed picture `width` wide.
pub fn button_at(rec: &Record, width: i32, x: i32, y: i32) -> Option<ButtonLook> {
    buttons(rec, width).into_iter().find(|(_, r)| r.contains(x, y)).map(|(b, _)| b)
}

/// Where a point (x, y) of the classic picture's coordinates that lies in XP's caption (y from
/// `-TALLER`) goes for the form to handle as a press on its own caption: a button's middle for an
/// XP button, else the same column on the classic caption's middle row, kept left of the classic
/// buttons (dragging, the double click that maximizes, the icon's menu).
pub fn classic_point(rec: &Record, x: i32, y: i32) -> (i32, i32) {
    let width = rec.size.0;
    if let Some(b) = button_at(rec, width, x, y + rec.taller()) {
        return (b.rect.x + b.rect.w / 2, b.rect.y + b.rect.h / 2);
    }
    let f = rec.kind.frame();
    let right = rec.buttons.iter().map(|b| b.rect.x).min().unwrap_or(width - f) - 3;
    (x.clamp(f, right.max(f)), f + 9)
}

/// Whether (x, y) of the classic picture's coordinates is in XP's caption.
pub fn in_caption(rec: &Record, y: i32) -> bool {
    y < rec.kind.caption_h() - rec.taller()
}

/// A point on XP's menu bar (its 19 rows and the white row, in the classic picture's
/// coordinates) as a row of the classic menu bar, for the form: `None` off the menu bar.
pub fn menu_bar_row(rec: &Record, y: i32) -> Option<i32> {
    let bar = rec.menu_bar.as_ref()?;
    let top = rec.kind.caption_h() - rec.taller();
    let first = bar.titles.first()?.1;
    (top..top + MENU_BAR_H + 1).contains(&y).then(|| (y - top + first.y).clamp(first.y, first.bottom() - 1))
}

/// XP's menu bar: 19 rows of ECE9D8 and a white row; a title under the pointer or open is a flat
/// 316AC5 box with white letters; behind, the titles ACA899 (the XP programs' survey, section 0).
pub const MENU_BAR_H: i32 = 19;
const MENU_FACE: u32 = 0xFFEC_E9D8;
const MENU_HOT: u32 = 0xFF31_6AC5;
const MENU_BEHIND: u32 = 0xFFAC_A899;

// Luna's pictures, looked up while the program is built (bevel-art `xp/luna-...`).
const CAPTION_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 66 * 58 * 4 }>("xp/luna-frame-caption", Look::WinXp);
const MAXIMIZED_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 66 * 58 * 4 }>("xp/luna-frame-maximized", Look::WinXp);
const LEFT_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 5 * 62 * 4 }>("xp/luna-frame-left", Look::WinXp);
const RIGHT_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 5 * 62 * 4 }>("xp/luna-frame-right", Look::WinXp);
const BOTTOM_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 49 * 10 * 4 }>("xp/luna-frame-bottom", Look::WinXp);
const BUTTON_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 21 * 168 * 4 }>("xp/luna-caption-button", Look::WinXp);
const CLOSE_PIC: crate::art::Pic = crate::art::pic_exactly::<{ 21 * 168 * 4 }>("xp/luna-close-button", Look::WinXp);
const MINIMIZE_GLYPH: crate::art::Pic = crate::art::pic_exactly::<{ 13 * 104 * 4 }>("xp/luna-glyph-minimize", Look::WinXp);
const MAXIMIZE_GLYPH: crate::art::Pic = crate::art::pic_exactly::<{ 13 * 104 * 4 }>("xp/luna-glyph-maximize", Look::WinXp);
const RESTORE_GLYPH: crate::art::Pic = crate::art::pic_exactly::<{ 13 * 104 * 4 }>("xp/luna-glyph-restore", Look::WinXp);
const CLOSE_GLYPH: crate::art::Pic = crate::art::pic_exactly::<{ 13 * 104 * 4 }>("xp/luna-glyph-close", Look::WinXp);
const HELP_GLYPH: crate::art::Pic = crate::art::pic_exactly::<{ 13 * 104 * 4 }>("xp/luna-glyph-help", Look::WinXp);

/// A part of the frame, for the larger masters (`master`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Caption,
    Maximized,
    Left,
    Right,
    Bottom,
    Button,
    Close,
    Glyph(TitleButton, bool),
    /// A part of XP's folder window (`folder::xp_bar`, `xp_folder`): looked up here too, so that
    /// one lookup holds every larger master.
    Folder(crate::folder::xp_bar::Part),
    /// Luna's scroll bar (`luna_scroll`): an arrow's button and glyph, the thumb, its gripper, the
    /// track (true: vertical).
    ScrollArrow,
    ScrollGlyph,
    ScrollThumb(bool),
    ScrollGripper(bool),
    ScrollTrack(bool),
    /// The Details header's background and its items (`folder::xp_files`).
    HeaderBack,
    HeaderItem,
    /// A tab (`folder::tabs`, XP's tab control).
    Tab,
    /// The task pane's header and its round button (`folder::xp_tasks`).
    TaskHeader,
    TaskButton,
    /// A control of the kit's Luna skin (`luna_controls::TABLE`, by its row's name): no master yet.
    Control(&'static str),
}

pub use crate::luna_masters::{Op, corner_insets, lay_icon_part, lay_part, lay_masters, master, parts, use_folder_masters, within};

/// Whether XP's pictures are drawn upscaled above size 1 (`xp_drawn`).
pub fn upscaled() -> bool {
    UPSCALED.load(Ordering::Relaxed)
}

/// The 1x picture of a frame part.
pub(crate) fn picture(part: Part) -> Icon {
    let (bytes, w): (crate::art::Pic, i32) = match part {
        Part::Folder(p) => return crate::folder::xp_bar::picture(p),
        // (the folder window's own parts: their painters hold their pictures)
        Part::ScrollArrow
        | Part::ScrollGlyph
        | Part::ScrollThumb(_)
        | Part::ScrollGripper(_)
        | Part::ScrollTrack(_)
        | Part::HeaderBack
        | Part::HeaderItem
        | Part::Tab
        | Part::TaskHeader
        | Part::TaskButton
        | Part::Control(_) => return Icon { width: 0, height: 0, pixels: Vec::new() },
        Part::Caption => (CAPTION_PIC, 66),
        Part::Maximized => (MAXIMIZED_PIC, 66),
        Part::Left => (LEFT_PIC, 5),
        Part::Right => (RIGHT_PIC, 5),
        Part::Bottom => (BOTTOM_PIC, 49),
        Part::Button => (BUTTON_PIC, 21),
        Part::Close => (CLOSE_PIC, 21),
        Part::Glyph(TitleButton::Minimize, _) => (MINIMIZE_GLYPH, 13),
        Part::Glyph(TitleButton::Maximize, false) => (MAXIMIZE_GLYPH, 13),
        Part::Glyph(TitleButton::Maximize, true) => (RESTORE_GLYPH, 13),
        Part::Glyph(TitleButton::Close, _) => (CLOSE_GLYPH, 13),
        Part::Glyph(TitleButton::Help, _) => (HELP_GLYPH, 13),
    };
    icon_of(bytes, w)
}

/// A picture stored as straight RGBA bytes, `w` wide, as an `Icon` (straight alpha).
pub fn icon_of(bytes: impl AsRef<[u8]>, w: i32) -> Icon {
    let bytes = bytes.as_ref();
    let pixels = bytes.chunks(4).map(|p| u32::from(p[3]) << 24 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])).collect();
    Icon { width: w, height: bytes.len() as i32 / 4 / w, pixels }
}

/// Lays a frame part at 1x over `fb` (the window's whole picture) and notes it (`Op`) for the
/// masters' way above size 1 (`lay_masters`).
fn lay(fb: &mut Framebuffer, ops: &mut Vec<Op>, part: Part, states: i32, state: i32, margins: (i32, i32, i32, i32), rect: Rect) {
    let pic = picture(part);
    let under = crate::luna_masters::snapshot(fb, rect);
    crate::xp::paint_part(fb, &pic, states, state, margins, rect, false);
    ops.push(Op { part, pic, states, state, margins, rect, clip: Rect::new(0, 0, fb.width, fb.height), under, icon: false, dropped: None });
}

/// Paints XP's frame over `fb`, the framed picture: the classic picture moved down `TALLER` rows
/// (`rec.size` plus those rows). `hot`: the button under the pointer. Gives back the parts laid.
///
/// A fixed window (the owner's XP, Folder Options): the caption is the picture's own 29 rows,
/// the bottom 3 rows by the theme's rule (the picture's rows 0, 3 and 4), and each side is the
/// 4-pixel side with its outer column cut (FrameLeft's and FrameRight's columns 1, 3 and 4).
pub fn paint(fb: &mut Framebuffer, rec: &Record, hot: Option<TitleButton>, menu_font: &crate::text::Font) -> Vec<Op> {
    let ops = paint_kind(fb, rec, hot);
    if let Some(bar) = &rec.menu_bar {
        paint_menu_bar(fb, rec.kind, bar, menu_font);
    }
    ops
}

/// XP's menu bar under the caption, the titles at their classic columns.
fn paint_menu_bar(fb: &mut Framebuffer, kind: Kind, bar: &MenuBar, font: &crate::text::Font) {
    let (f, top) = (kind.frame(), kind.caption_h());
    let inner = fb.width - 2 * f;
    fb.fill(Rect::new(f, top, inner, MENU_BAR_H), MENU_FACE);
    fb.fill(Rect::new(f, top + MENU_BAR_H, inner, 1), 0xFFFF_FFFF);
    for (label, r, look) in &bar.titles {
        let lit = *look != crate::window::TitleLook::Plain;
        let r = Rect::new(r.x, top, r.w, MENU_BAR_H);
        if lit {
            fb.fill(r, MENU_HOT);
        }
        let color = if lit { 0xFFFF_FFFF } else if bar.active { 0xFF00_0000 } else { MENU_BEHIND };
        font.draw_label(fb, (r.x + 6, r.y + 2), label, i32::MAX, color, bar.show_keys);
    }
}

fn corners(fb: &mut Framebuffer) {
    let w = fb.width;
    for (y, &inset) in CORNER.iter().enumerate() {
        for x in 0..inset {
            fb.set(x, y as i32, 0);
            fb.set(w - 1 - x, y as i32, 0);
        }
    }
}

fn paint_kind(fb: &mut Framebuffer, rec: &Record, hot: Option<TitleButton>) -> Vec<Op> {
    let mut ops = Vec::new();
    let (w, h) = (fb.width, fb.height);
    let kind = rec.kind;
    let (f, ch) = (kind.frame(), kind.caption_h());
    let state = i32::from(!rec.active);
    let caption = if kind == Kind::Maximized { Part::Maximized } else { Part::Caption };
    lay(fb, &mut ops, caption, 2, state, (28, 35, 9, 17), Rect::new(0, 0, w, ch));
    if f > 0 {
        let side = h - ch - f;
        if kind == Kind::Fixed {
            for (part, x) in [(Part::Left, 0), (Part::Right, w - 3)] {
                // (noted in the 4-pixel strip's place, its outer column left out: the masters' way
                // lays them so)
                let at = Rect::new(x - 1, ch, 4, side);
                let under = crate::luna_masters::snapshot(fb, at);
                let pic = picture(part);
                let mut four = Framebuffer::new(4, side, 0);
                crate::xp::paint_part(&mut four, &pic, 2, state, (2, 2, 0, 0), Rect::new(0, 0, 4, side), false);
                fb.blit_part(&four, Rect::new(1, 0, 3, side), x, ch);
                ops.push(Op { part, pic, states: 2, state, margins: (2, 2, 0, 0), rect: at, clip: Rect::new(x, ch, 3, side), under, icon: false, dropped: None });
            }
        } else {
            lay(fb, &mut ops, Part::Left, 2, state, (2, 2, 0, 0), Rect::new(0, ch, f, side));
            lay(fb, &mut ops, Part::Right, 2, state, (2, 2, 0, 0), Rect::new(w - f, ch, f, side));
        }
        if kind == Kind::Fixed {
            // The 4-row bottom (the picture's rows 0, 1, 3, 4) without its second row.
            let at = Rect::new(0, h - 3, w, 3);
            let under = crate::luna_masters::snapshot(fb, at);
            let pic = picture(Part::Bottom);
            let mut four = Framebuffer::new(w, 4, 0);
            crate::xp::paint_part(&mut four, &pic, 2, state, (5, 5, 2, 2), Rect::new(0, 0, w, 4), false);
            fb.blit_part(&four, Rect::new(0, 0, w, 1), 0, h - 3);
            fb.blit_part(&four, Rect::new(0, 2, w, 2), 0, h - 2);
            ops.push(Op { part: Part::Bottom, pic, states: 2, state, margins: (5, 5, 2, 2), rect: at, clip: at, under, icon: false, dropped: Some(1) });
        } else {
            lay(fb, &mut ops, Part::Bottom, 2, state, (5, 5, 2, 2), Rect::new(0, h - f, w, f));
        }
        corners(fb);
    }
    let shown = buttons(rec, w);
    if let Some(icon) = &rec.icon {
        // Calculator's, Minesweeper's and Solitaire's classic pictures show as XP's own (XP's controls).
        let icon = &crate::luna_controls::program_icon(icon).unwrap_or_else(|| icon.clone());
        draw_xp_icon(fb, (0, 0), icon, f + 2, f + 4, |n| CAPTION_BIGGER.get().and_then(|b| b(icon, n)));
    }
    let font = crate::text::xp_caption();
    let x = f + if rec.icon.is_some() { TEXT_X_ICON } else { TEXT_X };
    let room = shown.first().map_or(w - f, |(_, r)| r.x) - 2 - x;
    let title = font.elide(&rec.title, room.max(0));
    let y = f + TEXT_Y;
    if rec.active {
        font.draw(fb, x + 1, y + 1, &title, SHADOW);
        font.draw(fb, x, y, &title, TEXT);
    } else {
        font.draw(fb, x, y, &title, TEXT_BEHIND);
    }
    for (b, r) in shown {
        let base = if !b.enabled {
            3
        } else if b.pressed {
            2
        } else if hot == Some(b.button) {
            1
        } else {
            0
        };
        let state = base + if rec.active { 0 } else { 4 };
        let back = if b.button == TitleButton::Close { Part::Close } else { Part::Button };
        lay(fb, &mut ops, back, 8, state, (5, 5, 5, 5), r);
        let glyph = Part::Glyph(b.button, kind == Kind::Maximized);
        lay(fb, &mut ops, glyph, 8, state, (0, 0, 0, 0), Rect::new(r.x + 4, r.y + 4, 13, 13));
    }
    ops
}

/// The title's place: its pen 22 pixels inside the frame after the icon (5 without one), its
/// cell's top 4 rows inside (the capitals' tops on the 8th row, as on the owner's XP).
const TEXT_X_ICON: i32 = 22;
const TEXT_X: i32 = 4;
const TEXT_Y: i32 = 4;


#[cfg(test)]
mod tests {
    use super::*;

    /// Luna's geometry as measured on the Reference PC and cross-checked on the
    /// owner's XP medium (2026-12-16): caption heights, the 21-square buttons
    /// stepping 23, the cut corners, the 19-row menu bar and its colours.
    #[test]
    fn luna_geometry_matches_the_measurements() {
        assert_eq!(Kind::Fixed.caption_h(), 29);
        assert_eq!(Kind::Sizable.caption_h(), 30);
        assert_eq!(Kind::Maximized.caption_h(), 26);
        assert_eq!(TALLER, 7);
        assert_eq!(CAPTION, 26);
        assert_eq!(CORNER, [5, 3, 2, 1, 1]);
        assert_eq!(BUTTON, 21);
        // Close, then Maximize, then Minimize, in a 400-wide fixed window.
        assert_eq!(button_rect(Kind::Fixed, 400, 0), Rect::new(374, 5, 21, 21));
        assert_eq!(button_rect(Kind::Fixed, 400, 1), Rect::new(351, 5, 21, 21));
        assert_eq!(button_rect(Kind::Fixed, 400, 2), Rect::new(328, 5, 21, 21));
        // A sizable window's frame is a pixel wider: buttons a pixel left/down.
        assert_eq!(button_rect(Kind::Sizable, 400, 0), Rect::new(373, 6, 21, 21));
        assert_eq!(button_rect(Kind::Maximized, 400, 0), Rect::new(377, 2, 21, 21));
        assert_eq!(MENU_BAR_H, 19);
        assert_eq!(MENU_FACE, 0xFFEC_E9D8);
        assert_eq!(MENU_HOT, 0xFF31_6AC5);
        assert_eq!(SHADOW, 0xFF0A_1883);
        assert_eq!(TEXT_BEHIND, 0xFFD8_E4F8);
    }
}
