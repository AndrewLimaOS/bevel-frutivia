//! Windows XP's Start menu (Luna, blue), Bevel95's XP bar style (brief 112; since brief 117 from
//! the owner's own XP: Luna's own pictures drawn by `xp::paint_part`, and cuts from the owner's
//! captures). 380 wide and 478 high as on the owner's XP: the user band (64 rows), the body (the
//! left and right columns' backgrounds from row 64, their first 3 rows the dark and orange lines,
//! to row 437), the bottom band (40).
//!
//! It is an ordinary `Menu` of the bar's menu machinery (`MenuStyle::XpStart`): its entries in a
//! fixed order (`menu`), laid out (`layout`) and painted (`paint`) here, so that the pointer, the
//! keys and the cascades (All Programs, My Recent Documents) work as the classic Start menu's do.
//!
//! The entries, in order: the pinned programs (Quick Launch's shortcuts), a separator, the
//! programs started most often, a separator, All Programs, the right column's ten with its two
//! separators, Log Off, Turn Off Computer. A separator always stands where it belongs, also after
//! an empty list (it is then not drawn): `item_at` counts on it.
//!
//! PROVISIONAL, and listed in decisions.md: the item under the pointer is filled 316AC5 with white
//! letters (the survey's guess); the bottom band's buttons show a white frame under the pointer (no
//! screenshot shows them); the user picture is the one cut from the screenshot. The user's name is
//! XP's own (`paint_name`: Franklin Gothic Medium smoothed, over its soft shadow), its shadow within a
//! few levels of the XP Reference PC's.

use crate::fb::{Framebuffer, Icon, Rect};
use crate::paint::{EntryKind, Menu, MenuEntry, MenuLayout};
use crate::text::{Font, Fonts};
use crate::theme::rgb;
use crate::art::{self, Look};
use crate::xp::paint_part;

/// Luna's Start menu pictures and the cuts from the owner's XP (bevel-art `xp/menu-...`).
const BAND_PIC: art::Pic = art::pic_exactly::<{ 120 * 63 * 4 }>("xp/menu-band", Look::WinXp);
const LEFT_PIC: art::Pic = art::pic_exactly::<{ 156 * 4 * 4 }>("xp/menu-left", Look::WinXp);
const RIGHT_PIC: art::Pic = art::pic_exactly::<{ 180 * 6 * 4 }>("xp/menu-right", Look::WinXp);
const LOGOFF_PIC: art::Pic = art::pic_exactly::<{ 97 * 39 * 4 }>("xp/menu-logoff", Look::WinXp);
const LOGOFF_BUTTONS_PIC: art::Pic = art::pic_exactly::<{ 72 * 48 * 4 }>("xp/menu-logoff-buttons", Look::WinXp);
const FRAME_PIC: art::Pic = art::pic_exactly::<{ 55 * 55 * 4 }>("xp/menu-user-frame", Look::WinXp);
const MORE_PIC: art::Pic = art::pic_exactly::<{ 4 * 2 * 4 }>("xp/menu-more", Look::WinXp);
const MORE_ARROW_PIC: art::Pic = art::pic_exactly::<{ 16 * 48 * 4 }>("xp/menu-more-arrow", Look::WinXp);
const USER_PIC: art::Pic = art::pic_exactly::<{ 48 * 48 * 4 }>("xp/menu-user-picture", Look::WinXp);
const SEP_LEFT_PIC: art::Pic = art::pic_exactly::<{ 160 * 2 * 4 }>("xp/menu-separator-left", Look::WinXp);
const SEP_RIGHT_PIC: art::Pic = art::pic_exactly::<{ 134 * 2 * 4 }>("xp/menu-separator-right", Look::WinXp);
const RIGHT_ICONS_PIC: art::Pic = art::pic_exactly::<{ 24 * 240 * 4 }>("xp/menu-right-icons", Look::WinXp);

/// XP's own picture of a program that has none (shell32's icon 3 at 32, from the owner's XP;
/// brief 123): what a left column row shows when the shell gives no picture, never a blank.
pub fn default_program_icon() -> Icon {
    const DEFAULT: art::Pic = art::pic_exactly::<{ 32 * 32 * 4 }>("xp4/icon/program-default-32", Look::WinXp);
    pic(DEFAULT, 32)
}

/// An RGBA picture `w` wide.
fn pic(bytes: impl AsRef<[u8]>, w: i32) -> Icon {
    let bytes = bytes.as_ref();
    let pixels: Vec<u32> = bytes.chunks(4).map(|p| u32::from(p[3]) << 24 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])).collect();
    Icon { width: w, height: pixels.len() as i32 / w, pixels }
}

/// Part `k` (`h` rows each) of a picture stacked top to bottom.
fn part(all: &Icon, k: i32, h: i32) -> Icon {
    let n = (all.width * h) as usize;
    Icon { width: all.width, height: h, pixels: all.pixels[k as usize * n..(k as usize + 1) * n].to_vec() }
}

/// Lays `p` as it is at (x, y) (its alpha as Windows lays it).
fn lay(fb: &mut Framebuffer, p: &Icon, x: i32, y: i32) {
    paint_part(fb, p, 1, 0, (0, 0, 0, 0), Rect::new(x, y, p.width, p.height), false);
}

/// Lays the 1x picture `p` at (x, y), recorded as `master` (an `xp4::MenuIcon` or `MenuIconHot`):
/// the UPSCALED way then draws XP's own icon at the final size there (briefs 122 and 123).
fn lay_icon(fb: &mut Framebuffer, p: &Icon, master: crate::xp4::Master, x: i32, y: i32) {
    crate::xp4::paint_part_as(master, fb, p, 1, 0, (0, 0, 0, 0), Rect::new(x, y, p.width, p.height), false);
}

/// The fill under the pointer of a left column entry `r` (40 high from x 2): XP's box, smaller than
/// the entry (the owner's menu-hot-left: x 8 to 183, 36 rows from 2 into the entry, 2 above its
/// picture). The entry stays the part the pointer reaches.
fn left_fill(r: Rect) -> Rect {
    Rect::new(r.x + 6, r.y + 2, 176, 36)
}

/// The same for a right column entry `r` (30 high from x 191): x 196 to 371, 26 rows from a row
/// above its icon (the owner's menu-hot-right-controlpanel and menu-hot-right2).
fn right_fill(r: Rect) -> Rect {
    Rect::new(r.x + 5, r.y + 2, 176, 26)
}

/// The right column's 1x icon `cut` (as XP drew it on the column, which `fb` holds at (x, y)) as XP
/// draws it over the fill instead: XP blends a picture's premultiplied colour with
/// `(d * (255 - a) + 127) / 255` of what is under it, so the column's share comes out and the
/// fill's goes in, `a` the icon's own alpha (`native`, XP's icon at 24). Opaque; equal to the
/// owner's menu-hot-right captures at every pixel.
fn over_fill(fb: &Framebuffer, cut: &Icon, native: &Icon, x: i32, y: i32) -> Icon {
    let share = |c: u32, a: u32| (c * (255 - a) + 127) / 255;
    let pixels = (0..24 * 24)
        .map(|i| {
            let (p, a, bg) = (cut.pixels[i as usize], native.pixels[i as usize] >> 24, fb.get(x + i % 24, y + i / 24));
            let ch = |v: u32, s: u32| (v >> s) & 255;
            let c = |s: u32| (ch(p, s) + share(ch(HOT, s), a)).saturating_sub(share(ch(bg, s), a)).min(255);
            0xFF00_0000 | (c(16) << 16) | (c(8) << 8) | c(0)
        })
        .collect();
    Icon { width: 24, height: 24, pixels }
}

/// The fill under the pointer (`HOT`, flat), recorded so that the UPSCALED way lays it in its 1x
/// box times the size.
fn hot_fill(fb: &mut Framebuffer, r: Rect) {
    let one = Icon { width: 1, height: 1, pixels: vec![HOT] };
    crate::xp4::paint_part_as(crate::xp4::Master::MenuFill, fb, &one, 1, 0, (0, 0, 0, 0), r, false);
}

/// All Programs' fill (`r` its entry, 35 rows from x 2): x 8 to 181, the arrow's 24 rows (the PC's
/// foldout-keys-allprograms-selected).
fn all_programs_fill(r: Rect) -> Rect {
    Rect::new(r.x + 6, r.y + 6, 174, 24)
}

/// The box entry `index` opens its fold-out beside (1x, from the menu's corner), and whether the
/// fold-out goes up from it: All Programs from its label and arrow (x 8 to 144, the arrow's rows;
/// the menu opens right of the arrow, its bottom on the arrow's: the PC's allprograms captures,
/// 145..361 x 217..523), My Recent Documents from its fill (its top on the fill's, right of it: the
/// PC's foldout-recent, 372 x 195).
pub fn cascade_box(menu: &Menu, layout: &MenuLayout, index: usize) -> Option<(Rect, bool)> {
    let r = *layout.rects.get(index)?;
    match item_at(menu, index)? {
        Item::AllPrograms => Some((Rect::new(r.x + 6, r.y + 6, 137, 24), true)),
        Item::Right(_) => Some((right_fill(r), false)),
        _ => None,
    }
}

/// The right column's entries, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Right {
    MyDocuments,
    MyRecentDocuments,
    MyPictures,
    MyMusic,
    MyComputer,
    ControlPanel,
    Printers,
    Help,
    Search,
    Run,
}

/// What an entry of the XP Start menu is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Pinned(usize),
    Often(usize),
    AllPrograms,
    Right(Right),
    LogOff,
    TurnOff,
}

/// The right column: entry, label (access key marked), bold, its icon (in `menu-right-icons`), its
/// icon's row in the body (the owner's XP: 30 apart, a separator 8 below an icon's end and 6 above
/// the next; SP3's "Set Program Access and Defaults" left out, the rows below it closed up).
const RIGHT: [(Right, &str, bool, i32, i32); 10] = [
    (Right::MyDocuments, "My &Documents", true, 0, 7),
    (Right::MyRecentDocuments, "My &Recent Documents", true, 1, 37),
    (Right::MyPictures, "My &Pictures", true, 2, 67),
    (Right::MyMusic, "My &Music", true, 3, 97),
    (Right::MyComputer, "My &Computer", true, 4, 127),
    (Right::ControlPanel, "Control P&anel", false, 5, 165),
    (Right::Printers, "Printers and &Faxes", false, 6, 195),
    (Right::Help, "&Help and Support", false, 7, 233),
    (Right::Search, "&Search", false, 8, 263),
    (Right::Run, "&Run...", false, 9, 293),
];

pub const WIDTH: i32 = 380;
pub const HEIGHT: i32 = 478;
const BAND_H: i32 = 64;
const BODY_Y: i32 = 67;
const BODY_H: i32 = 370;
const BOTTOM_Y: i32 = BODY_Y + BODY_H;
/// Left column items: 40 high from 4 into the body, x 2 to 189; icons 32×32 6 in and 4 down, the
/// label 44 in (screen x 46), its capitals 15 down.
const LEFT: (i32, i32) = (2, 188);
const LEFT_TOP: i32 = 4;
const ITEM_H: i32 = 40;
const SEP_H: i32 = 8;
/// The list's room, down to the line over All Programs (body row 333: two pinned, their line and six used fit, as in the screenshots).
const LEFT_ROOM: i32 = 329;
/// All Programs: its picture 188×35 at body row 335 (the body's last 35 rows).
const ALL_PROGRAMS_H: i32 = 35;
/// The right column: x 191 to 372, items 32 high, icons 24×24 7 in, labels 34 in.
const RIGHT_X: i32 = 191;
/// The left column's width (the right one's background from here); the bottom band's height.
const LEFT_W: i32 = 190;
const LOGOFF_H: i32 = 40;
const RIGHT_W: i32 = 182;
/// The fill under the pointer (the survey's guess: XP's highlight color).
pub const HOT: u32 = rgb(0x316AC5);
const LEFT_TEXT: u32 = rgb(0x373738);
const RIGHT_TEXT: u32 = rgb(0x0A246A);
/// The bottom band's two buttons (their pictures are part of the band's): Log Off and Turn Off.
const LOG_OFF: Rect = Rect::new(170, BOTTOM_Y + 7, 72, 28);
const TURN_OFF: Rect = Rect::new(245, BOTTOM_Y + 7, 130, 28);

/// How many programs stand in the left column: all pinned that fit, then up to six of the most
/// often used (brief 112), as many as fit above All Programs.
pub fn fitting(pinned: usize, often: usize) -> (usize, usize) {
    fitting_in(pinned, often, LEFT_ROOM)
}

fn fitting_in(pinned: usize, often: usize, room: i32) -> (usize, usize) {
    let p = pinned.min((room.max(0) / ITEM_H) as usize);
    let left = room - p as i32 * ITEM_H - if p > 0 { SEP_H } else { 0 };
    let o = often.min(6).min((left.max(0) / ITEM_H) as usize);
    (p, o)
}

/// The body's rows the right column's first `r` entries need.
fn right_needs(r: usize) -> i32 {
    if r == 0 { 0 } else { RIGHT[r - 1].4 + 24 + 4 }
}

/// The menu for a room `max_h` rows high (the screen above the bar, in the look's pixels): as the
/// screenshots while 478 fit; on a shorter screen the body shrinks, the often-used programs go
/// first, then the pinned ones, then the right column's entries from its bottom; All Programs and
/// the bottom band always stay (the review of brief 112, finding 3: the menu covered the bar and
/// ran off the screen). Returns the counts (pinned, often, right) and the body's height.
pub fn fit(pinned: usize, often: usize, max_h: i32) -> (usize, usize, usize, i32) {
    let body = (max_h - (HEIGHT - BODY_H)).clamp(ALL_PROGRAMS_H + 6, BODY_H);
    let (p, o) = fitting_in(pinned, often, LEFT_ROOM - (BODY_H - body));
    let r = (0..=RIGHT.len()).rev().find(|&r| right_needs(r) <= body).unwrap_or(0);
    (p, o, r, body)
}

/// The XP Start menu for the Windows user `user`, the pinned programs (names and 32×32 pictures)
/// and the most often used ones.
pub fn menu(user: &str, pinned: &[(String, Option<Icon>)], often: &[(String, Option<Icon>)]) -> Menu {
    menu_in(user, pinned, often, HEIGHT)
}

/// `menu` for a room `max_h` rows high (`fit`).
pub fn menu_in(user: &str, pinned: &[(String, Option<Icon>)], often: &[(String, Option<Icon>)], max_h: i32) -> Menu {
    let (p, o, r, body) = fit(pinned.len(), often.len(), max_h);
    let mut entries: Vec<MenuEntry> = Vec::new();
    for (name, icon) in &pinned[..p] {
        let mut e = MenuEntry::item(name, icon.clone());
        e.bold = true;
        entries.push(e);
    }
    entries.push(MenuEntry::separator());
    for (name, icon) in &often[..o] {
        entries.push(MenuEntry::item(name, icon.clone()));
    }
    entries.push(MenuEntry::separator());
    let mut all = MenuEntry::submenu("All &Programs", None);
    all.bold = true;
    entries.push(all);
    for (k, &(which, label, bold, ..)) in RIGHT.iter().enumerate().take(r) {
        if k == 5 || k == 7 {
            entries.push(MenuEntry::separator());
        }
        let mut e = if which == Right::MyRecentDocuments { MenuEntry::submenu(label, None) } else { MenuEntry::item(label, None) };
        e.bold = bold;
        entries.push(e);
    }
    entries.push(MenuEntry::item("&Log Off", None));
    entries.push(MenuEntry::item("T&urn Off Computer", None));
    let xp_fit = (body < BODY_H || r < RIGHT.len()).then_some((body, r));
    Menu { entries, user: user.to_string(), xp_fit, ..Menu::default() }
}

/// The body's height and the right column's entries of a menu made by `menu_in`.
fn shape(menu: &Menu) -> (i32, usize) {
    menu.xp_fit.unwrap_or((BODY_H, RIGHT.len()))
}

/// What the entries after the often-used list's line are, in order (`None`: a separator).
fn tail(r: usize) -> Vec<Option<Item>> {
    let mut t = vec![Some(Item::AllPrograms)];
    for (k, entry) in RIGHT.iter().enumerate().take(r) {
        if k == 5 || k == 7 {
            t.push(None);
        }
        t.push(Some(Item::Right(entry.0)));
    }
    t.extend([Some(Item::LogOff), Some(Item::TurnOff)]);
    t
}

/// The pinned and often-used counts of a menu made by `menu` (from its first two separators).
fn counts(menu: &Menu) -> (usize, usize) {
    let mut seps = menu.entries.iter().enumerate().filter(|(_, e)| e.kind == EntryKind::Separator).map(|(i, _)| i);
    let first = seps.next().unwrap_or(0);
    let second = seps.next().unwrap_or(first + 1);
    (first, second - first - 1)
}

/// What entry `index` of a menu made by `menu` is.
pub fn item_at(menu: &Menu, index: usize) -> Option<Item> {
    let (p, o) = counts(menu);
    if index < p {
        return Some(Item::Pinned(index));
    }
    if index > p && index <= p + o {
        return Some(Item::Often(index - p - 1));
    }
    let k = index.checked_sub(p + o + 2)?;
    // All Programs, then the right column with its separators after its 5th and 7th, then the two.
    tail(shape(menu).1).get(k).copied().flatten()
}

/// Where each entry goes (`MenuLayout`, one rectangle per entry: the part filled under the pointer;
/// a separator's is its line's place, empty when its list is).
pub fn layout(menu: &Menu) -> MenuLayout {
    let (p, o) = counts(menu);
    let mut rects = Vec::with_capacity(menu.entries.len());
    let mut y = BODY_Y + LEFT_TOP;
    for _ in 0..p {
        rects.push(Rect::new(LEFT.0, y, LEFT.1, ITEM_H));
        y += ITEM_H;
    }
    rects.push(if p > 0 { Rect::new(0, y, 191, SEP_H) } else { Rect::new(0, y, 0, 0) });
    if p > 0 {
        y += SEP_H;
    }
    for _ in 0..o {
        rects.push(Rect::new(LEFT.0, y, LEFT.1, ITEM_H));
        y += ITEM_H;
    }
    let (body, r) = shape(menu);
    let all_y = all_programs_y(body);
    // The line over All Programs (body rows 334 and 335 on the owner's XP: its second row is All
    // Programs' first, so its rectangle is the first row only).
    rects.push(Rect::new(0, BODY_Y + all_y - 1, 191, 1));
    rects.push(Rect::new(LEFT.0, BODY_Y + all_y, LEFT.1, ALL_PROGRAMS_H));
    for (k, &(.., icon_y)) in RIGHT.iter().enumerate().take(r) {
        if k == 5 || k == 7 {
            rects.push(Rect::new(RIGHT_X - 1, BODY_Y + icon_y - 6, 190, 2));
        }
        rects.push(Rect::new(RIGHT_X, BODY_Y + icon_y - 3, RIGHT_W, 30));
    }
    let shift = body - BODY_H;
    rects.push(Rect { y: LOG_OFF.y + shift, ..LOG_OFF });
    rects.push(Rect { y: TURN_OFF.y + shift, ..TURN_OFF });
    MenuLayout { width: WIDTH, height: HEIGHT + shift, rects, shortcut_x: 0, frame: 0, columns: vec![(0, WIDTH)], lines: Vec::new(), scroll: None }
}

/// All Programs' row in a body `body` high (335 in the screenshots' 370).
fn all_programs_y(body: i32) -> i32 {
    body - ALL_PROGRAMS_H
}

/// Draws `text` (its access key underlined when `keys`) with its capitals' top at `cap_top`.
fn text(fb: &mut Framebuffer, font: &Font, x: i32, cap_top: i32, label: &str, color: u32, keys: bool) {
    // Tahoma 8's capitals are 8 rows tall, standing on the baseline.
    let y = cap_top + 8 - font.ascent;
    font.draw_label(fb, (x, y), label, i32::MAX, color, keys);
}

/// Where the user's name stands in the band: the pen at x 67, the letters' cell from row 20 (the
/// XP Reference PC, every name; `core/tests/xp_name.rs`).
const NAME_X: i32 = 67;
const NAME_Y: i32 = 20;
/// The most the name may take, its "..." included: to the band's right edge (XP kept a name 313
/// wide whole and cut one that would have been 323 to "...", as DrawText's DT_END_ELLIPSIS does;
/// the XP Reference PC with two long names).
pub const NAME_ROOM: i32 = WIDTH - NAME_X;
/// The name's soft shadow colour (Luna's StartPanel.UserPane TextShadowColor 9 66 139).
const NAME_SHADOW: u32 = 0x09_428B;

/// The user's name as XP drew it (Luna's StartPanel.UserPane: Franklin Gothic Medium 14 pt, white,
/// smoothed in XP's Standard way, `text::xp_user_name`, over a soft shadow): first the shadow, for
/// each pixel n of the letters' pixels with any ink in the block from one column left and one row
/// above to two columns right and three rows below it, 16 n - 3 of 09428B (the same rule as XP's
/// desktop labels, `xp_desktop`), laid as those are; then the letters. Every letter's pixel and
/// place equal the XP Reference PC's; the shadow's pixels are within a few levels (decisions.md, the XP
/// look's letters). A longer name ends in "..." (`NAME_ROOM`).
fn paint_name(fb: &mut Framebuffer, user: &str) {
    let font = crate::text::xp_user_name();
    let name = font.elide(user, NAME_ROOM);
    // The letters' ink, 2 pixels in from the mask's corner.
    let (w, h) = (font.measure(&name) + 8, font.height + 4);
    let mut mask = Framebuffer::new(w, h, 0xFF00_0000);
    font.draw(&mut mask, 2, 2, &name, 0xFFFF_FFFF);
    let inked = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && mask.get(x, y) & 0xFF_FFFF != 0;
    for my in -1..h + 3 {
        for mx in -2..w + 2 {
            let mut n = 0;
            for dy in -1..=3 {
                for dx in -1..=2 {
                    n += i32::from(inked(mx - dx, my - dy));
                }
            }
            let a = (16 * n - 3).clamp(0, 255) as u32;
            let (x, y) = (NAME_X - 2 + mx, NAME_Y - 2 + my);
            if a == 0 || x < 0 || y < 0 || x >= fb.width || y >= fb.height {
                continue;
            }
            let back = fb.get(x, y);
            let ch = |k: u32| {
                let (s, b) = ((NAME_SHADOW >> k) & 0xFF, (back >> k) & 0xFF);
                let s = if s <= 128 { s + 1 } else { s };
                (s * a + b * (255 - a)).div_ceil(255).min(255) << k
            };
            fb.set(x, y, 0xFF00_0000 | ch(16) | ch(8) | ch(0));
        }
    }
    font.draw(fb, NAME_X, NAME_Y, &name, rgb(0xFFFFFF));
}

/// Paints the XP Start menu (`fb` `WIDTH`×`HEIGHT`).
pub fn paint(fb: &mut Framebuffer, fonts: &Fonts, menu: &Menu, layout: &MenuLayout) {
    // The user band (StartUserPanel, margins 59, 60, 62, 0). Its rounded top corners are
    // see-through (Luna's key colour): what `fb` held shows there, as the desktop does on XP; the
    // bar's menu window lets what is behind it through there (brief 125).
    let band = pic(BAND_PIC, 120);
    crate::xp4::paint_part_as(crate::xp4::Master::MenuBand, fb, &band, 1, 0, (59, 60, 62, 0), Rect::new(0, 0, WIDTH, BAND_H), false);
    // The user picture (the account's own, else chess, one of XP's stock pictures) in its frame
    // (UserTileBackground, margins 6, 10, 6, 10: 62 square at 1, 1, the picture at 9, 9 on the
    // owner's XP).
    crate::xp4::paint_part_as(crate::xp4::Master::MenuFrame, fb, &pic(FRAME_PIC, 55), 1, 0, (6, 10, 6, 10), Rect::new(1, 1, 62, 62), false);
    lay(fb, &menu.user_picture.as_ref().map_or_else(|| pic(USER_PIC, 48), |own| own.square(48)), 9, 9);
    if !menu.user.is_empty() {
        paint_name(fb, &menu.user);
    }
    // The body: the left column (ProgList, margins 2, 153, 3, 0) and the right one (PlacesList,
    // margins 172, 7, 3, 1) from the band's bottom (their first 3 rows the dark and orange lines)
    // to the row before the bottom band (Logoff, margins 49, 47, 0, 38).
    let bottom_y = BODY_Y + shape(menu).0;
    let body = Rect::new(0, BAND_H, LEFT_W, bottom_y + 1 - BAND_H);
    crate::xp4::paint_part_as(crate::xp4::Master::MenuLeft, fb, &pic(LEFT_PIC, 156), 1, 0, (2, 153, 3, 0), body, false);
    crate::xp4::paint_part_as(crate::xp4::Master::MenuRight, fb, &pic(RIGHT_PIC, 180), 1, 0, (172, 7, 3, 1), Rect { x: LEFT_W, w: WIDTH - LEFT_W, ..body }, false);
    // All Programs' part (MorePrograms, margins 3, 0, 0, 1: its frame column 738BD0, its last row
    // the column's bottom line), the last 30 rows of the left column.
    crate::xp4::paint_part_as(crate::xp4::Master::MenuMore, fb, &pic(MORE_PIC, 4), 1, 0, (3, 0, 0, 1), Rect::new(0, bottom_y - 29, LEFT_W, 30), false);
    crate::xp4::paint_part_as(crate::xp4::Master::MenuLogoff, fb, &pic(LOGOFF_PIC, 97), 1, 0, (49, 47, 0, 38), Rect::new(0, bottom_y + 1, WIDTH, LOGOFF_H), false);
    let buttons = pic(LOGOFF_BUTTONS_PIC, 72);
    let keys = menu.show_keys;
    for (i, entry) in menu.entries.iter().enumerate() {
        let Some(r) = layout.rects.get(i).copied() else { continue };
        let hot = menu.hover == Some(i);
        let Some(item) = item_at(menu, i) else {
            // A separator: the left column's or the right one's line.
            if entry.kind == EntryKind::Separator && r.w > 0 {
                // The left line 4 into its gap (body row 88 after two pinned), or where its rectangle
                // starts (over All Programs); the right one where its rectangle starts.
                if r.x < RIGHT_X - 1 {
                    // 5 into the pinned list's gap (row 156), or where its rectangle starts.
                    lay(fb, &pic(SEP_LEFT_PIC, 160), 18, if r.h == SEP_H { r.y + 5 } else { r.y });
                } else {
                    lay(fb, &pic(SEP_RIGHT_PIC, 134), 219, r.y);
                }
            }
            continue;
        };
        match item {
            Item::Pinned(_) | Item::Often(_) => {
                if hot {
                    hot_fill(fb, left_fill(r));
                }
                if let Some(icon) = &entry.icon {
                    fb.draw_icon(icon, r.x + 6, r.y + 4);
                }
                let font = if entry.bold { fonts.bold } else { fonts.regular };
                let label = font.elide(&entry.label, r.right() - 4 - (r.x + 44));
                text(fb, font, r.x + 44, r.y + 15, &label, if hot { rgb(0xFFFFFF) } else { LEFT_TEXT }, keys);
            }
            Item::AllPrograms => {
                // Its label right-aligned before the arrow (MoreProgramsArrow, at 129, 6 into the
                // row on the owner's XP). Under the pointer only the arrow changes (its own lighter
                // picture; no fill: the XP Reference PC's menu-hot-allprograms). Chosen by a key, or with its
                // menu open, XP fills its box (x 8 to 181, the arrow's 24 rows) and its label is
                // white (the PC's foldout-keys-allprograms-selected; with the menu open the menu
                // lies over the box from x 145: allprograms-hot-row, foldout-keys-right-first).
                let filled = menu.open_child == Some(i) || (hot && keys);
                if filled {
                    hot_fill(fb, all_programs_fill(r));
                }
                let w = fonts.bold.measure("All Programs");
                text(fb, fonts.bold, 129 - 6 - w, r.y + 13, &entry.label, if filled { rgb(0xFFFFFF) } else { LEFT_TEXT }, keys);
                let state = i32::from(hot || filled);
                crate::xp4::paint_part_as(crate::xp4::Master::MenuMoreArrow, fb, &pic(MORE_ARROW_PIC, 16), 2, state, (0, 0, 0, 0), Rect::new(129, r.y + 6, 16, 24), false);
            }
            Item::Right(which) => {
                let &(_, _, bold, icon, _) = RIGHT.iter().find(|r| r.0 == which).unwrap_or(&RIGHT[0]);
                // The icon as cut on the column's blue. Under the pointer XP lays the same icon,
                // its own alpha over the fill: the cut with the column taken out and the fill put
                // in by XP's blend (`over_fill`). Upscaled, XP's own icon at the final size in
                // both states.
                let (ix, iy) = (r.x + 7, r.y + 3);
                let mut p = part(&pic(RIGHT_ICONS_PIC, 24), icon, 24);
                if hot {
                    p = over_fill(fb, &p, &crate::xp4::menu_icon(icon as u8, 24), ix, iy);
                }
                let color = if hot {
                    hot_fill(fb, right_fill(r));
                    rgb(0xFFFFFF)
                } else {
                    RIGHT_TEXT
                };
                lay_icon(fb, &p, crate::xp4::Master::MenuIcon(icon as u8), ix, iy);
                let font = if bold { fonts.bold } else { fonts.regular };
                text(fb, font, r.x + 34, r.y + 11, &entry.label, color, keys);
                if which == Right::MyRecentDocuments {
                    // Its arrow, as the classic menus' arrow: 4 rows pointing right.
                    let (ax, ay) = (r.x + 174, r.y + 12);
                    for k in 0..4 {
                        fb.vline(ax + k, ay + k, 7 - 2 * k, color);
                    }
                }
            }
            Item::LogOff | Item::TurnOff => {
                // Its picture (LogoffButtons: log off the second, turn off the third; the hot
                // picture under the pointer) and its white label.
                let k = if item == Item::LogOff { 1 } else { 2 };
                let state = i32::from(hot);
                let icon = Icon { width: 24, height: 24, pixels: (0..24 * 24).map(|i| buttons.pixels[((state * 24 + i / 24) * 72 + k * 24 + i % 24) as usize]).collect() };
                // Upscaled: XP's own icon at the final size (the theme's normal picture is that icon
                // pixel for pixel); under the pointer the theme's hot picture, a lighter drawing
                // with the same outline that has no larger version, made from the icon
                // (`xp4::MenuIconHot`).
                let n = 9 + k as u8;
                let master = if hot { crate::xp4::Master::MenuIconHot(n) } else { crate::xp4::Master::MenuIcon(n) };
                lay_icon(fb, &icon, master, r.x + 6, r.y + 2);
                let label = if item == Item::LogOff { "Log Off" } else { "Turn Off Computer" };
                text(fb, fonts.regular, r.x + 33, r.y + 10, label, rgb(0xFFFFFF), false);
            }
        }
    }
}

/// The 1x boxes of the menu's live program pictures (the pinned and the often-used programs': 32×32
/// at 6, 4 in their entry), by entry index: above size 1 the caller draws a true picture of the
/// final size there (the owner, 2026-11-25).
pub fn live_icon_boxes(menu: &Menu, layout: &MenuLayout) -> Vec<(usize, Rect)> {
    (0..menu.entries.len())
        .filter(|&i| matches!(item_at(menu, i), Some(Item::Pinned(_) | Item::Often(_))))
        .filter_map(|i| layout.rects.get(i).map(|r| (i, Rect::new(r.x + 6, r.y + 4, 32, 32))))
        .collect()
}

/// The programs started most often (brief 112), as their file keeps them: a line each, how many
/// times, the name shown, the program's shortcut or file ("3\tNotepad\tC:\...\Notepad.lnk").
/// Lines that do not read are left out.
fn often_lines(text: &str) -> Vec<(u32, String, String)> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let n = parts.next()?.trim().parse().ok()?;
            let name = parts.next()?.to_string();
            let target = parts.next()?.to_string();
            (!name.is_empty() && !target.is_empty()).then_some((n, name, target))
        })
        .collect()
}

/// The file's text after `target` (shown as `name`) was started once more. At most 50 programs are
/// kept (the least used go).
pub fn often_counted(text: &str, name: &str, target: &str) -> String {
    let mut lines = often_lines(text);
    match lines.iter_mut().find(|(_, _, t)| t.eq_ignore_ascii_case(target)) {
        Some(line) => {
            line.0 = line.0.saturating_add(1);
            line.1 = name.to_string();
        }
        None => lines.push((1, name.to_string(), target.to_string())),
    }
    lines.sort_by_key(|l| std::cmp::Reverse(l.0));
    // At most 50: of the least used, the one counted longest ago goes (the first of them: equal
    // counts keep the file's order, a newcomer joins at their end), never the one just counted.
    // The review of brief 112, finding 6: a new program was dropped at once; the review of brief
    // 114: then the newcomer before it was, so a program started once lasted only until the next.
    while lines.len() > 50 {
        let others = lines.iter().enumerate().filter(|(_, (_, _, t))| !t.eq_ignore_ascii_case(target));
        let Some(least) = others.clone().map(|(_, l)| l.0).min() else { break };
        match others.clone().find(|(_, l)| l.0 == least).map(|(k, _)| k) {
            Some(k) => {
                lines.remove(k);
            }
            None => break,
        }
    }
    lines.iter().map(|(n, name, target)| format!("{n}\t{name}\t{target}\n")).collect()
}

/// Whether `target` is a program for the often-used list (a shortcut, a program file, an app of
/// Windows' own list): never a document or a folder that Quick Search also lists (the review of
/// brief 112, finding 7).
pub fn often_counts(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    target.starts_with(crate::programs::APP_PREFIX)
        || [".lnk", ".exe", ".appref-ms", ".url", ".com", ".bat", ".cmd"].iter().any(|e| lower.ends_with(e))
}

/// Whether a row Quick Search found, `target` of kind `kind` (what the shortcut was read to open),
/// counts: a program's name alone is not enough, a shortcut to a document, a web page or a folder
/// never counts (the review of brief 114, Job 1 item 7: Quick Search's "everything" lists them).
pub fn often_counts_found(target: &str, kind: crate::find::Target) -> bool {
    use crate::find::Target;
    often_counts(target) && matches!(kind, Target::Program | Target::Unknown)
}

/// The `n` programs started most often (name, target), the most first; equal counts in the file's
/// order.
pub fn often_top(text: &str, n: usize) -> Vec<(String, String)> {
    let mut lines = often_lines(text);
    lines.sort_by_key(|l| std::cmp::Reverse(l.0));
    lines.into_iter().take(n).map(|(_, name, target)| (name, target)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The often-used list: counted, the most first, at most the six asked for; a broken line is
    /// left out; a program counted again keeps one line.
    #[test]
    fn the_programs_used_most_come_first() {
        let mut text = String::new();
        for (name, target, times) in [("Notes", "C:\\p\\notes.lnk", 2), ("Paint", "C:\\p\\paint.lnk", 5), ("Games", "C:\\p\\games.lnk", 1)] {
            for _ in 0..times {
                text = often_counted(&text, name, target);
            }
        }
        assert_eq!(often_top(&text, 6), [("Paint".into(), "C:\\p\\paint.lnk".into()), ("Notes".into(), "C:\\p\\notes.lnk".into()), ("Games".into(), "C:\\p\\games.lnk".into())]);
        assert_eq!(often_top(&text, 1).len(), 1);
        assert_eq!(text.lines().count(), 3);
        assert_eq!(often_top("x\tbroken\n2\tNotes\tC:\\n.lnk\n", 6), [("Notes".into(), "C:\\n.lnk".into())]);
        assert!(often_top("", 6).is_empty(), "it starts empty");
        // Finding 6: past 50, a new program still comes in (the least used other goes).
        let mut text = String::new();
        for i in 0..50 {
            text = often_counted(&text, &format!("P{i}"), &format!("C:\\p{i}.lnk"));
        }
        text = often_counted(&text, "New", "C:\\new.lnk");
        assert_eq!(text.lines().count(), 50);
        assert!(text.contains("C:\\new.lnk"), "the one just counted stays");
        text = often_counted(&text, "New", "C:\\new.lnk");
        assert_eq!(often_top(&text, 1), [("New".into(), "C:\\new.lnk".into())], "and climbs");
        // The review of brief 114: a program started once survives the next newcomers; the one
        // counted longest ago among the least used goes first.
        text = often_counted(&text, "Once", "C:\\once.lnk");
        assert!(!text.contains("C:\\p0.lnk") && !text.contains("C:\\p1.lnk"), "the oldest ones at 1 went");
        for i in 0..5 {
            text = often_counted(&text, "Next", &format!("C:\\next{i}.lnk"));
        }
        assert!(text.contains("C:\\once.lnk"), "the one started once is still there");
        assert!((0..5).all(|i| text.contains(&format!("C:\\next{i}.lnk"))), "and so are the newcomers after it");
        assert!(!text.contains("C:\\p6.lnk") && text.contains("C:\\p7.lnk"));
        assert_eq!(text.lines().count(), 50);
        // Finding 7: programs only.
        assert!(often_counts("C:\\Users\\x\\Start Menu\\Notes.lnk") && often_counts("C:\\Tools\\tool.EXE"));
        assert!(!often_counts("C:\\Users\\x\\Documents\\letter.docx") && !often_counts("C:\\Users\\x\\Pictures"));
        // Quick Search's rows go by what the shortcut was read to open.
        use crate::find::Target;
        assert!(often_counts_found("C:\\s\\Notes.lnk", Target::Program) && often_counts_found("C:\\s\\Panel.lnk", Target::Unknown));
        for kind in [Target::Document, Target::Folder, Target::Web] {
            assert!(!often_counts_found("C:\\s\\Letter.lnk", kind), "{kind:?}");
        }
    }

    fn names(n: usize) -> Vec<(String, Option<Icon>)> {
        (0..n).map(|i| (format!("Program {i}"), None)).collect()
    }

    /// The user's name (decisions.md, the XP look's letters): XP's Franklin Gothic Medium 19 px,
    /// smoothed, white from (67, 20), over a soft 09428B shadow reaching one pixel left and above
    /// and up to three right and four below the letters; a name too long for the band ends in
    /// "..." at its right edge, as the XP Reference PC cut it.
    #[test]
    fn the_name_is_xps_franklin_gothic_over_a_soft_shadow() {
        let font = crate::text::xp_user_name();
        assert_eq!((font.name.as_str(), font.height, font.ascent), ("Franklin Gothic Medium", 24, 18));
        assert_eq!(font.measure("Christopher Montgomery-Wellington III"), 313, "as XP drew it");
        assert_eq!(font.elide("Christopher Montgomery-Wellington III", NAME_ROOM), "Christopher Montgomery-Wellington III");
        assert_eq!(font.elide("Christopher Montgomery-Wellington of Somerset", NAME_ROOM), "Christopher Montgomery-Wellington ...");
        let band = |user: &str| {
            let mut fb = Framebuffer::new(WIDTH, BAND_H, 0xFF20_70D0);
            paint_name(&mut fb, user);
            fb
        };
        let (plain, named) = (band(""), band("I"));
        let changed: Vec<(i32, i32)> = (0..BAND_H).flat_map(|y| (0..WIDTH).map(move |x| (x, y))).filter(|&(x, y)| plain.get(x, y) != named.get(x, y)).collect();
        // "I": one stem; its white, then the shadow around it (only darker than the band).
        let white: Vec<&(i32, i32)> = changed.iter().filter(|&&(x, y)| named.get(x, y) == 0xFFFF_FFFF).collect();
        assert!(!white.is_empty(), "the letter is white where it is fully inked");
        let (x0, x1) = (white.iter().map(|p| p.0).min().unwrap(), white.iter().map(|p| p.0).max().unwrap());
        let (y0, y1) = (white.iter().map(|p| p.1).min().unwrap(), white.iter().map(|p| p.1).max().unwrap());
        assert!(x0 >= NAME_X && y0 >= NAME_Y, "the letter from the pen");
        for &(x, y) in &changed {
            assert!((x0 - 1..=x1 + 3).contains(&x) && (y0 - 1..=y1 + 4).contains(&y), "({x}, {y}) is beyond the shadow's reach");
        }
        let below = named.get(x0, y1 + 2);
        assert!(below & 0xFF < 0xD0 && below & 0xFF > 0x8B, "a share of 09428B under the letter: {below:08X}");
        assert!(plain.pixels.iter().all(|&p| p == 0xFF20_70D0), "no name, nothing drawn");
    }

    /// The entries and what each is, with and without lists; separators always where they belong.
    #[test]
    fn every_entry_is_known_by_its_place() {
        let m = menu("User", &names(2), &names(6));
        assert_eq!(item_at(&m, 0), Some(Item::Pinned(0)));
        assert_eq!(item_at(&m, 1), Some(Item::Pinned(1)));
        assert_eq!(item_at(&m, 2), None, "a separator");
        assert_eq!(item_at(&m, 3), Some(Item::Often(0)));
        assert_eq!(item_at(&m, 8), Some(Item::Often(5)));
        assert_eq!(item_at(&m, 10), Some(Item::AllPrograms));
        assert_eq!(item_at(&m, 11), Some(Item::Right(Right::MyDocuments)));
        assert_eq!(item_at(&m, 12), Some(Item::Right(Right::MyRecentDocuments)));
        assert_eq!(item_at(&m, 16), None, "the right column's first line");
        assert_eq!(item_at(&m, 17), Some(Item::Right(Right::ControlPanel)));
        assert_eq!(item_at(&m, 21), Some(Item::Right(Right::Search)));
        assert_eq!(item_at(&m, 22), Some(Item::Right(Right::Run)));
        assert_eq!(item_at(&m, 23), Some(Item::LogOff));
        assert_eq!(item_at(&m, 24), Some(Item::TurnOff));
        assert_eq!(item_at(&m, 25), None);
        assert_eq!(m.entries.len(), 25);
        assert_eq!(m.entries[12].kind, EntryKind::Submenu, "My Recent Documents opens the documents");
        assert_eq!(m.entries[10].kind, EntryKind::Submenu, "All Programs opens Programs");
        // Nothing pinned, nothing used yet: All Programs is the first entry that is a program's.
        let m = menu("User", &[], &[]);
        assert_eq!(item_at(&m, 2), Some(Item::AllPrograms));
        assert_eq!(item_at(&m, 15), Some(Item::LogOff));
        assert_eq!(item_at(&m, 16), Some(Item::TurnOff));
        let l = layout(&m);
        assert_eq!((l.rects[0].w, l.rects[1].w), (0, 191), "the empty list's line is not drawn; the one over All Programs is");
    }

    /// The review of brief 112, finding 3: on a short screen the menu shortens to its room (never
    /// over the bar, never off the screen): the often-used programs go first, then the pinned
    /// ones, then the right column's entries from its bottom; All Programs and the bottom band
    /// stay; every entry still lies inside the menu and is found by its place.
    #[test]
    fn the_menu_shortens_to_a_short_screen() {
        use crate::paint::MenuStyle;
        assert_eq!(fit(2, 6, 478), (2, 6, 10, 370), "room enough: as the screenshots");
        assert_eq!(fit(2, 6, 900), (2, 6, 10, 370));
        let mut last = (usize::MAX, usize::MAX, usize::MAX);
        for room in [478, 460, 420, 384, 354, 300, 250, 200, 150, 100] {
            let m = menu_in("User", &names(2), &names(6), room);
            let l = layout(&m);
            assert!(l.height <= room.max(HEIGHT - BODY_H + ALL_PROGRAMS_H + 6), "{room}: {}", l.height);
            let (p, o, r, _) = fit(2, 6, room);
            // Dropped in the order asked: often first, then pinned, then the right column.
            assert!(o <= last.1 && p <= last.0 && r <= last.2, "{room}");
            if p < 2 {
                assert_eq!(o, 0, "{room}: the pinned go only after every often-used one");
            }
            last = (p, o, r);
            let kinds: Vec<Item> = (0..m.entries.len()).filter_map(|i| item_at(&m, i)).collect();
            assert!(kinds.contains(&Item::AllPrograms) && kinds.contains(&Item::LogOff) && kinds.contains(&Item::TurnOff), "{room}");
            assert_eq!(kinds.iter().filter(|k| matches!(k, Item::Right(_))).count(), r);
            for i in (0..m.entries.len()).filter(|&i| m.selectable(i, MenuStyle::XpStart)) {
                let rect = l.rects[i];
                assert!(rect.bottom() <= l.height, "{room}: entry {i} inside");
                assert_eq!(l.hit(&m, MenuStyle::XpStart, rect.x + 5, rect.y + 5), Some(i), "{room}: entry {i}");
            }
        }
        // 1366×768 at Size 2: 384 rows less the bar's 30.
        let (p, o, r, body) = fit(2, 6, 354);
        assert_eq!(body, 354 - 108);
        assert!(r < 10 || o < 6 || p < 2);
    }

    /// The keys: the menu machinery's arrows go through the entries that can be highlighted, in
    /// the order left column, right column, bottom band; the separators never; the pointer finds
    /// an entry by its place.
    #[test]
    fn the_keys_and_the_pointer_reach_every_entry() {
        use crate::paint::MenuStyle;
        let m = menu("User", &names(2), &names(6));
        let reachable: Vec<usize> = (0..m.entries.len()).filter(|&i| m.selectable(i, MenuStyle::XpStart)).collect();
        assert_eq!(reachable.len(), 2 + 6 + 1 + 10 + 2);
        assert!(reachable.iter().all(|&i| item_at(&m, i).is_some()));
        let l = layout(&m);
        let at = |i: usize| (l.rects[i].x + 5, l.rects[i].y + 5);
        for &i in &reachable {
            let (x, y) = at(i);
            assert_eq!(l.hit(&m, MenuStyle::XpStart, x, y), Some(i), "{i}");
        }
        assert_eq!(l.hit(&m, MenuStyle::XpStart, 30, 30), None, "the user band is no entry");
    }

    /// The layout: 380×478 as the screenshots; the left column's items 40 high from 4 into the
    /// body, All Programs at body row 335, the right column's items around their icons; as many
    /// programs as fit (pinned first, at most six used).
    #[test]
    fn the_menu_is_laid_out_as_the_screenshots() {
        let m = menu("User", &names(2), &names(6));
        let l = layout(&m);
        assert_eq!((l.width, l.height), (380, 478));
        assert_eq!(l.rects[0], Rect::new(2, 71, 188, 40));
        assert_eq!(l.rects[3], Rect::new(2, 159, 188, 40), "after the pinned two and their line");
        assert_eq!(l.rects[10], Rect::new(2, 402, 188, 35), "All Programs");
        // The right column's items 30 apart around their icons (the owner's XP: icons at 74, 104..).
        assert_eq!(l.rects[11], Rect::new(191, 71, 182, 30), "My Documents");
        assert_eq!(l.rects[12].y - l.rects[11].y, 30);
        assert!(l.rects[8].bottom() <= 67 + 333, "the six fit above the line");
        assert_eq!(fitting(2, 9), (2, 6));
        assert_eq!(fitting(0, 9), (0, 6));
        assert_eq!(fitting(5, 9), (5, 3));
        assert_eq!(fitting(12, 3), (8, 0));
        // Every entry's place lies inside the menu, none over another.
        for (i, a) in l.rects.iter().enumerate() {
            assert!(a.x >= 0 && a.right() <= 380 && a.y >= 0 && a.bottom() <= 478, "{i}");
            for b in l.rects.iter().skip(i + 1) {
                assert!(a.w == 0 || b.w == 0 || !(a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()), "{a:?} {b:?}");
            }
        }
    }
}
