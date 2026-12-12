//! Windows 7 Basic's taskbar (Windows 7 without its see-through glass): its layout and its
//! painting at 1x, from the owner's own Windows 7 (brief 116: the Reference PC made from the
//! owner's disc; its captures and the pictures in its own theme file, in bevel-art `seven/...`).
//! The platform fills a [`SevenBar`] and calls [`layout`] and [`paint`].
//!
//! The bar is 40 rows high, two top lines and a fill; both ends are a darker zone with a 39-column
//! fade into the body (the right zone is the notification area, so its fade moves with it); the
//! Start orb sits on the left zone (normal, under the pointer, pressed, menu open); program slots
//! are 60x40, 62 apart from x=59; a pinned program that is not running is its bare 32x32 picture
//! (a frame under the pointer and pressed), a running one has the theme's task button laid over
//! the bar (its face a white of 0x15 with the dark outline, premultiplied as Windows stores it),
//! the window in front a lighter one; two and three or more windows of one program are a stack (the
//! frame narrower, the theme's edge picture beside it); the notification area has the arrow for
//! hidden icons on its button, 16x16 icons 24 apart and a two-line clock; Show desktop is the last
//! 15 columns. A full bar narrows its slots to 48, then pages with Windows' own small arrows
//! ([`slot_widths`], [`layout_paged`]). At 125%, 150% and 200% ([`Dpi`], [`layout_at`]) the bar is
//! laid out and painted in the screen's own pixels as Windows 7 drew those scales.
//!
//! A running program's button under the pointer has Windows 7's coloured light ([`Light`], its
//! "colour hot-track"), measured on the contributor's VM at 100%.
//!
//! PROVISIONAL: the coloured light at scales other than 100% (the 100% light stretched), the
//! flashing button's fades (`flash_look`: within about 5 levels mid-fade), the orb's overhang above the
//! bar (Windows draws it 7 rows above the bar in a window of its own; Bevel95's bar paints only
//! inside the bar), a bar with no notification icons (the arrow's place is a guess), the clock's
//! letters (plain Tahoma 8 pt standing in for Windows 7's smoothed Segoe UI 9 pt), the clock's width
//! (given by the caller), the boxes under a notification icon and the clock at 175% and above
//! (measured at 100% and 150%), the clock's box turning from under the pointer to pressed at once
//! (Windows 7 fades it in about 150 ms).
//!
//! The Start menu is in [`menu`].

pub mod flyout;
pub mod glass;
pub mod jump;
pub mod key_dialog;
pub mod menu;
pub mod network;
pub mod overflow;
pub mod peek;
pub mod popup;
pub mod preview;
pub mod search;
pub mod tray_drag;
pub mod volume;
pub mod window_anim;

use crate::art::{Look, Pic as ArtPic};
use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Font;

/// The bar's height at 1x.
pub const HEIGHT: i32 = 40;
/// The orb's picture: x 0..56 (it covers the left zone).
pub const ORB_W: i32 = 56;
/// The left zone's last column; the fade follows on columns 56..=94.
pub const LEFT_ZONE_END: i32 = 55;
/// The fade's width in columns, at both ends.
pub const FADE: i32 = 39;
/// The first program slot's x, a slot's size and the step from one slot to the next.
pub const FIRST_SLOT: i32 = 59;
pub const SLOT_W: i32 = 60;
pub const SLOT_STEP: i32 = 62;
/// A program's 32x32 picture within its slot.
pub const ICON_X: i32 = 14;
pub const ICON_Y: i32 = 4;
pub const ICON: i32 = 32;
/// Show desktop: the last columns of the bar.
pub const SHOW_DESKTOP_W: i32 = 15;
/// The notification area, counted from the right zone's first column: the arrow (9x7) at +6,
/// row 18; the first icon at +27, row 13, then every 24 columns.
pub const ARROW_X: i32 = 6;
pub const ARROW_Y: i32 = 18;
pub const ARROW_W: i32 = 9;
pub const ARROW_H: i32 = 7;
/// The arrow's button: 24 columns from the zone's first one.
pub const ARROW_BUTTON_W: i32 = 24;
/// A stack's frame: this many columns narrower than its slot for two windows and for three or
/// more, the theme's edge picture (8 wide) right after it (the owner's captures).
pub const STACK_TWO: i32 = 5;
pub const STACK_MORE: i32 = 8;
pub const STACK_EDGE_W: i32 = 8;
/// A full bar (brief 116, the owner's captures task-bar-filling-15..21 and task-bar-full): the
/// slots share the room from `FIRST_SLOT` to the zone, a slot and its 2-column gap at most
/// `SLOT_STEP` and at least `MIN_STEP` (a slot 48 wide); past that the bar pages, with Windows'
/// own page arrows `PAGE_W` wide in the fade's last columns before the zone, the slots' room
/// ending a column before them.
pub const SLOT_GAP: i32 = 2;
pub const MIN_STEP: i32 = 50;
pub const PAGE_W: i32 = 17;
pub const TRAY_ICON_X: i32 = 27;
/// The first icon's column from the zone's first one when no icon is hidden and the arrow is not
/// drawn (brief 125; PROVISIONAL: where the arrow's button ended, at every scale).
pub const NO_ARROW_X: i32 = 3;
pub const TRAY_ICON_Y: i32 = 13;
pub const TRAY_ICON_STEP: i32 = 24;
pub const TRAY_ICON: i32 = 16;
/// The clock's space starts this many columns after the last icon's right edge.
pub const CLOCK_GAP: i32 = 9;
/// The rows where the time's and the date's letters start (the top of their digits).
pub const TIME_TOP: i32 = 8;
pub const DATE_TOP: i32 = 25;
/// The clock's letters: white.
pub const CLOCK_COLOR: u32 = 0xFFFF_FFFF;

/// The screen scale Windows 7 draws the bar for, in quarters of 100% (brief 118: Windows 7 had
/// custom scalings, so every size Bevel95 offers, 1 to 8, is drawn by its rule). Measured on the
/// owner's PC at 100, 125, 150, 175 and 200% (`private/probes/win7-pc/scales.md`): laid out anew
/// (the bar icon + 8 high, slots icon + 28, the notification icons a quarter of 64 per quarter),
/// Windows' own picture where one exists for the scale (the largest not above it: the orb, the
/// hidden-icons arrow), every other part the 100% picture as a nine-grid (its margins 1:1, its
/// middle nearest: one-pixel lines stay one pixel, the fades 39, Show desktop 15). Formulas are
/// marked; values only measured at the five scales are tables, carried on past 200% by their last
/// step (PROVISIONAL).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dpi {
    quarters: i32,
}

impl Default for Dpi {
    fn default() -> Dpi {
        Dpi::P100
    }
}

/// Windows 7's own measured sizes in quarters (its 200, 175, 150, 125 and 100%), largest first.
const MEASURED: [i32; 5] = [8, 7, 6, 5, 4];

/// How the 7 style draws Bevel95's size `quarters` (2026-12-08, the person's decision: "a scaled
/// version of the other ones" until 7's large sizes are measured): up to 2 Windows 7's own drawing
/// at that size (`Dpi`, not enlarged: the factor is 1); above 2 the picture of a measured size,
/// laid out and drawn there, enlarged as a whole, so every part, letter, picture and box keeps the
/// proportions Windows 7 gave it. The size: the largest measured one that the size is a whole
/// number of times (2.5 = 1.25 × 2, 3 = 1.5 × 2, 3.5 = 1.75 × 2, 3.75 = 1.25 × 3, 4 = 2 × 2,
/// enlarged in clean blocks), else the largest that it is a quarter step of times, enlarged the
/// even way (area average: 2.25 = 1.5 × 1.5, 2.75 = 1 × 2.75, 3.25 = 1 × 3.25). The window's
/// layout, hit-testing and the strip it keeps all come from the measured size times the factor.
pub fn enlarged(quarters: i32) -> (Dpi, crate::scale::Scale) {
    use crate::scale::{Scale, Way};
    let q = quarters.clamp(4, 32);
    if q <= 8 {
        return (Dpi { quarters: q }, Scale::ONE);
    }
    if let Some(&b) = MEASURED.iter().find(|&&b| q % b == 0) {
        return (Dpi { quarters: b }, Scale::whole(q / b));
    }
    let b = MEASURED.iter().copied().find(|&b| (4 * q) % b == 0).unwrap_or(4);
    (Dpi { quarters: b }, Scale::from_quarters(4 * q / b).with_way(Way::Even))
}

impl Dpi {
    pub const P100: Dpi = Dpi { quarters: 4 };
    pub const P125: Dpi = Dpi { quarters: 5 };
    pub const P150: Dpi = Dpi { quarters: 6 };
    pub const P175: Dpi = Dpi { quarters: 7 };
    pub const P200: Dpi = Dpi { quarters: 8 };

    /// The scale for Bevel95's size in quarters (4 is 100%), any size it offers (4 to 32).
    pub const fn from_quarters(quarters: i32) -> Option<Dpi> {
        if quarters >= 4 && quarters <= 32 { Some(Dpi { quarters }) } else { None }
    }

    /// The scale in quarters.
    pub const fn quarters(self) -> i32 {
        self.quarters
    }

    /// A value measured at 100..200% (`table[q - 4]`), carried on past 200% by its last step.
    const fn measured(self, table: [i32; 5]) -> i32 {
        let q = self.quarters;
        if q <= 8 { table[(q - 4) as usize] } else { table[4] + (table[4] - table[3]) * (q - 8) }
    }

    /// The bar's height (formula: the icon and 8).
    pub const fn height(self) -> i32 {
        self.icon() + 8
    }

    /// A program's picture, square (formula: 8 per quarter, Windows' large icon size).
    pub const fn icon(self) -> i32 {
        self.quarters * 8
    }

    /// A slot's full width (the picture and 14 on each side).
    pub const fn slot_w(self) -> i32 {
        self.icon() + 28
    }

    /// The orb's bitmap (square: 54 is 6805, whose bar part the 100% cut is): the largest of
    /// explorer.exe's four not above the scale (175% takes the 150% one, as on the owner's PC).
    pub const fn orb_side(self) -> i32 {
        match self.quarters {
            8.. => 106,
            6 | 7 => 81,
            5 => 66,
            _ => 54,
        }
    }

    /// The left zone's last column (the orb's width and one).
    pub const fn left_zone_end(self) -> i32 {
        self.orb_side() + 1
    }

    /// The first slot's x.
    pub const fn first_slot(self) -> i32 {
        self.left_zone_end() + 4
    }

    /// The narrowest a slot's share gets before the bar pages (measured at 100%: a slot 12
    /// narrower than its full width; the same 12 elsewhere, PROVISIONAL).
    pub const fn min_step(self) -> i32 {
        self.slot_w() - 10
    }

    /// A notification icon (square; formula: 4 per quarter), and the step from one to the next
    /// (formula: one and a half icons).
    pub const fn tray_icon(self) -> i32 {
        self.quarters * 4
    }

    pub const fn tray_step(self) -> i32 {
        self.tray_icon() * 3 / 2
    }

    /// The first notification icon's column from the zone's first one (table: 27, 38, 52, 60, 68).
    pub const fn tray_x(self) -> i32 {
        self.measured([27, 38, 52, 60, 68])
    }

    /// The icons' row (table: 13, 15, 17, 19, 22; centred and a row lower, two at 200%: the
    /// owner's s200-desktop shows the speaker's foot on row 53).
    pub const fn tray_y(self) -> i32 {
        self.measured([13, 15, 17, 19, 22])
    }

    /// The gap from the last icon to the clock's space (formula, PROVISIONAL: 9 at 100%, scaled).
    pub const fn clock_gap(self) -> i32 {
        9 * self.quarters / 4
    }

    /// The hidden-icons arrow's theme picture (width, state height: the largest of 1062, 1063,
    /// 1064 not above the scale) and its place from the zone's first column and the bar's top
    /// (table, from the glyph's measured place: x 0, 3, 7, 11, 14; y 11, 13, 15, 19, 24).
    const fn arrow_picture(self) -> (i32, i32, i32, i32) {
        let (w, h) = match self.quarters {
            6.. => (29, 28),
            5 => (25, 24),
            _ => (21, 20),
        };
        (w, h, self.measured([0, 3, 7, 11, 14]), self.measured([11, 13, 15, 19, 24]))
    }

    /// The clock's two lines' first rows (table: time 8, 9, 11, 12, 14; date 25, 31, 37, 42, 47).
    pub const fn clock_rows(self) -> (i32, i32) {
        (self.measured([8, 9, 11, 12, 14]), self.measured([25, 31, 37, 42, 47]))
    }

    /// The stand-in letters' size for the scale (Tahoma, regular; PROVISIONAL: Windows 7 drew
    /// Segoe UI 9 pt at the screen's DPI): 11 px at 100%, 2 more per quarter, at most 25 (the
    /// largest stored: Windows' letter maker here takes no taller Tahoma; 2.75 and up keep it).
    pub const fn letters_px(self) -> i32 {
        let px = 11 + 2 * (self.quarters - 4);
        if px > 25 { 25 } else { px }
    }

    /// Windows 7's own letters' size (brief 120): Segoe UI 9 pt at the scale, 12, 15, 18, 21, 24 px
    /// at 100..200% (3 a quarter); past 200% the 200% one (PROVISIONAL: no capture there).
    pub const fn segoe_px(self) -> i32 {
        let px = 12 + 3 * (self.quarters - 4);
        if px > 24 { 24 } else { px }
    }

    /// Windows 7's own letters at the scale: Segoe UI with ClearType as the owner's Windows 7
    /// drew it (`text::segoe`), regular or the italic (the search box's hint).
    pub fn letters(self, italic: bool) -> &'static Font {
        crate::text::segoe(self.segoe_px(), italic)
    }
}

/// What the orb shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Orb {
    #[default]
    Normal,
    /// While the Start menu is open (the glow).
    MenuOpen,
    /// Under the pointer.
    Hot,
    /// Held down (the menu opens on the press, so this shows only for a moment).
    Pressed,
    /// Lighting up under the pointer or going out: this much of the way from `Normal` to `Hot`
    /// (of 255).
    Glowing(u8),
}

/// `a` and `b` mixed channel by channel (alpha too), `n` of 255 of the way to `b`.
fn mix(a: u32, b: u32, n: u8) -> u32 {
    let n = u32::from(n);
    [24, 16, 8, 0].iter().fold(0, |acc, &s| {
        acc | ((((a >> s) & 255) * (255 - n) + ((b >> s) & 255) * n + 127) / 255) << s
    })
}

/// A small button's state (Show desktop, the hidden-icons arrow).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Press {
    #[default]
    Normal,
    Hot,
    Pressed,
}

impl Press {
    fn index(self) -> i32 {
        match self {
            Press::Normal => 0,
            Press::Hot => 1,
            Press::Pressed => 2,
        }
    }
}

/// What a program slot holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotKind {
    /// Pinned and not running: only its picture (a frame under the pointer and pressed).
    Pinned,
    /// Running, not in front.
    Running,
    /// Its window is in front.
    Front,
}

/// One program slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub kind: SlotKind,
    /// Its 32x32 picture (None: nothing drawn).
    pub icon: Option<Icon>,
    /// How many windows the program has (2, and 3 or more, show as a stack; 0 or 1 one button).
    pub windows: usize,
    pub hot: bool,
    pub pressed: bool,
    /// Windows 7 Basic: the half of its flashing that shows the orange button (the theme's state 7).
    pub flashing: bool,
    /// Aero: its flashing (FlashWindowEx), if it flashes.
    pub flash: Option<Flash>,
    /// Windows 7's coloured light over a running program's button under the pointer.
    pub light: Option<Light>,
    /// The program's progress on its button (ITaskbarList3).
    pub progress: Option<Progress>,
    /// A pinned program just started from its slot, before its window shows: how lit Windows 7's
    /// launch feedback is, 0 to 255 (`launch_look`).
    pub launch: u8,
}

/// Windows 7's feedback on a pinned slot clicked to start its program, `ms` after the click: the
/// button in front's frame (state 4) lights up and holds until the program's first window takes
/// the slot, else goes out after `LAUNCH_HOLD_MS`. Measured on the contributor's VM at 100% (a pinned
/// program with no window, 2026-12-10): from 250 ms it lights up, nearly whole by 890 ms, slowing
/// down; it holds, and from 5050 ms goes out evenly in 1050 ms. 0: nothing shows (over).
pub fn launch_look(ms: u32) -> u8 {
    let t = ms as f32;
    let lit = if t < LAUNCH_HOLD_MS as f32 {
        let p = ((t - 250.0) / 640.0).clamp(0.0, 1.0);
        1.0 - (1.0 - p) * (1.0 - p)
    } else {
        1.0 - ((t - LAUNCH_HOLD_MS as f32) / 1050.0).min(1.0)
    };
    (lit * 255.0).round() as u8
}

/// When the launch feedback starts going out if no window came (ms after the click).
pub const LAUNCH_HOLD_MS: u32 = 5050;
/// When the launch feedback is out.
pub const LAUNCH_END_MS: u32 = LAUNCH_HOLD_MS + 1050;

/// A program's progress on its button (ITaskbarList3's states; the value is done of 65534, as
/// the taskbar receives it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// Green (TBPF_NORMAL).
    Normal(u16),
    /// Yellow (TBPF_PAUSED).
    Paused(u16),
    /// Red (TBPF_ERROR).
    Error(u16),
    /// The marquee (TBPF_INDETERMINATE), at this time of the bar's clock in milliseconds.
    Indeterminate(u32),
}

/// A button's flashing, as the taskbar hears it (measured on the contributor's VM at 100%): `on` since
/// the window's last HSHELL_FLASH, else since the HSHELL_REDRAW that ended it; `ms` how long ago.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flash {
    pub on: bool,
    pub ms: u32,
}

/// The flashing button's light (`Flash`), 0xRRGGBB (measured).
pub const FLASH_LIGHT: u32 = 0xFFE466;

/// How much of a flashing button's orange (the theme's state 7, under the frame) and of its light
/// (`FLASH_LIGHT`, over the orange) show, of 255 (measured on the contributor's VM: each HSHELL_FLASH
/// lights both within 50 ms; they hold 1050 ms, then dim five times 2020 ms each, down and up, to
/// half the orange and a sixth of the light, then in 2000 ms the light goes out and the orange is
/// whole, and stays; an HSHELL_REDRAW lights both and puts the light out in 400 ms, the orange in
/// 560). The halves of FlashWindowEx's blinks (530 ms) end before the dimming.
pub fn flash_look(flash: Flash) -> (u8, u8) {
    let t = flash.ms as f32;
    let (orange, light) = if !flash.on {
        ((1.0 - t / 560.0).max(0.0), (1.0 - t / 400.0).max(0.0).powf(1.5))
    } else if t < 50.0 {
        (t / 50.0, t / 50.0)
    } else if t < 1050.0 {
        (1.0, 1.0)
    } else if t < 11150.0 {
        let p = (t - 1050.0) % 4040.0 / 2020.0;
        let d = if p < 1.0 { p } else { 2.0 - p };
        (1.0 - 0.51 * d, 1.0 - 0.83 * d)
    } else {
        let s = ((t - 11150.0) / 2000.0).min(1.0);
        (0.49 + 0.51 * s, 0.17 * (1.0 - (s * 1.6).min(1.0)).powi(2))
    };
    ((orange * 255.0).round() as u8, (light * 255.0).round() as u8)
}

/// Windows 7's light over a running program's button under the pointer (its "colour hot-track"):
/// the colour of the program's picture ([`hot_colour`]), strongest along the button's rim and
/// under the pointer, whitest at the bottom under the pointer. Explorer draws it in code: here it
/// is the light measured on the contributor's VM at 100% (bevel-art `seven/hot-light`), laid under
/// the button's frame. Only the light fades in and out (`lit`); the frame turns at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Light {
    /// The pointer's column in the bar (the light's middle is 2 columns to its right at 100%).
    pub x: i32,
    /// Its colour, 0xRRGGBB.
    pub colour: u32,
    /// How lit, 0 to 255 (measured: 200 ms to light up, 280 ms to go out, both even).
    pub lit: u8,
}

/// Windows' light blue for a picture with no colour of its own (black, grey, white, see-through).
pub const HOT_DEFAULT: u32 = 0x33C1FF;

/// The colour Windows 7 lights a program's button with, from its picture (measured on the
/// contributor's VM with test pictures): only opaque pixels whose channels are at least 49 apart
/// count; they are grouped by the top two bits of each channel, and the group with the most
/// pixels (the first in red, green, blue order on a tie) gives its average. None: `HOT_DEFAULT`.
pub fn hot_colour(icon: &Icon) -> u32 {
    let mut groups = [(0u32, [0u32; 3]); 64];
    for &p in &icon.pixels {
        let (a, c) = (p >> 24, [(p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF]);
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        if a < 255 || hi - lo < 49 {
            continue;
        }
        let group = &mut groups[((c[0] >> 6) << 4 | (c[1] >> 6) << 2 | c[2] >> 6) as usize];
        group.0 += 1;
        for (sum, v) in group.1.iter_mut().zip(c) {
            *sum += v;
        }
    }
    let best = groups.iter().fold(&(0, [0; 3]), |best, g| if g.0 > best.0 { g } else { best });
    if best.0 == 0 {
        return HOT_DEFAULT;
    }
    let avg = |i: usize| (best.1[i] + best.0 / 2) / best.0;
    avg(0) << 16 | avg(1) << 8 | avg(2)
}

impl Slot {
    /// A slot of `kind` with its picture: one window, not under the pointer.
    pub fn new(kind: SlotKind, icon: Option<Icon>) -> Slot {
        Slot { kind, icon, windows: 1, hot: false, pressed: false, flashing: false, flash: None, light: None, progress: None, launch: 0 }
    }

    /// The task button picture's state (1014: 1 running, 2 under the pointer, 3 pressed, 4 in
    /// front, 5 in front under the pointer, 6 in front pressed, 7 flashing; a pinned program that
    /// is not running: 9 under the pointer, 10 pressed, found on the owner's PC), if a frame shows.
    pub fn frame_state(&self) -> Option<i32> {
        match self.kind {
            SlotKind::Pinned if self.pressed => Some(10),
            SlotKind::Pinned if self.hot => Some(9),
            SlotKind::Pinned => None,
            SlotKind::Running if self.flashing => Some(7),
            // Aero's flashing: the running frame over the orange (`paint_slot`), under the pointer too.
            SlotKind::Running if self.flash.is_some() => Some(1),
            SlotKind::Running if self.pressed => Some(3),
            SlotKind::Running if self.hot => Some(2),
            SlotKind::Running => Some(1),
            SlotKind::Front if self.pressed => Some(6),
            SlotKind::Front if self.hot => Some(5),
            SlotKind::Front => Some(4),
        }
    }
}

/// What the bar holds: everything the platform fills.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SevenBar {
    pub orb: Orb,
    pub slots: Vec<Slot>,
    /// The notification icons shown (16x16), left to right.
    pub tray_icons: Vec<Icon>,
    /// The hidden-icons arrow's button and Show desktop.
    pub arrow: Press,
    /// The box of hidden icons is open (brief 125): the arrow's button in its open state (cut from
    /// the owner's capture at 100%; elsewhere the theme picture's pressed state, PROVISIONAL).
    pub arrow_open: bool,
    pub show_desktop: Press,
    /// The page arrows of a full bar (shown when the layout pages; pressed shows as under the
    /// pointer: PROVISIONAL, no capture shows it held).
    pub pages: Press,
    /// Each notification icon's box, in `tray_icons`' order (fewer: the rest normal): under the
    /// pointer, how lit (0 to 255: it fades, `seven_bar`), or pressed.
    pub tray_boxes: Vec<(Press, u8)>,
    /// The clock's box: under the pointer or pressed (at once).
    pub clock_box: Press,
    /// The clock's two lines.
    pub time: String,
    pub date: String,
    /// The clock's space in columns (from the last icon's right edge + 9 to the zone's end).
    /// Windows makes it wider than the letters (79 for "20/10/2018", 70 for "1/24/2025" in the
    /// screenshots); how it is chosen is not known: PROVISIONAL, the caller decides
    /// ([`clock_space_for`] is a stand-in).
    pub clock_space: i32,
    /// Aero: the glass behind the bar (`glass::glass`, the layout's size), the theme's composited
    /// pictures laid over it. None: Windows 7 Basic.
    pub glass: Option<Framebuffer>,
    /// The language button's letters ("FR"; empty: no button, `Layout::language`) and its box.
    pub language: String,
    pub language_box: Press,
}

/// Where everything goes on a bar `width` wide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub width: i32,
    /// The right zone's first column (the notification area's left edge); the fade is the 39
    /// columns before it.
    pub zone: i32,
    pub slots: Vec<Rect>,
    pub arrow: Rect,
    /// The arrow's button (24 wide, the whole bar's height, from the zone's first column).
    pub arrow_button: Rect,
    /// Whether the arrow shows (brief 125: not when no icon is hidden; then `arrow` and
    /// `arrow_button` are empty and the icons start 3 columns into the zone).
    pub arrow_shown: bool,
    pub tray_icons: Vec<Rect>,
    /// The clock's space, first and last column (inclusive).
    pub clock: (i32, i32),
    pub show_desktop: Rect,
    /// The page arrows, when the slots are a page of a full bar (up: the top half).
    pub pages: Option<Rect>,
    /// The scale it is laid out for, and the bar's height.
    pub dpi: Dpi,
    pub height: i32,
    /// How wide a theme picture's one-pixel margin lines are drawn (`thick_lines`; 1 as Windows 7).
    pub thick: i32,
    /// The language button (`SevenBar::language`), right before the zone; the slots and the page
    /// arrows end before it. Empty (at the zone): no button.
    pub language: Rect,
}

/// The room the slots share on a bar whose zone begins at `zone`: from the first slot to a column
/// before the zone, or before the page arrows when the bar pages. Measured: 804 and 787 on the
/// owner's bar (zone 864, arrows at 847).
pub fn slot_room(dpi: Dpi, zone: i32, paged: bool) -> i32 {
    let end = if paged { zone - PAGE_W } else { zone };
    end - 1 - dpi.first_slot()
}

/// The widths of `n` slots sharing `room` columns (each slot with the gap after it): full width
/// (60 at 100%) while each share allows it; else equal shares, the first `room % n` a column wider
/// (the owner's captures: 14 slots in 804 are 6 of 58 and 8 of 57); `None` when a share would be
/// under `Dpi::min_step` (the bar pages).
pub fn slot_widths(dpi: Dpi, room: i32, n: usize) -> Option<Vec<i32>> {
    if n == 0 {
        return Some(Vec::new());
    }
    let count = i32::try_from(n).ok()?;
    if room < dpi.min_step() * count {
        return None;
    }
    let step = room / count;
    if step >= dpi.slot_w() + SLOT_GAP {
        return Some(vec![dpi.slot_w(); n]);
    }
    let wider = room % count;
    Some((0..count).map(|i| step + i32::from(i < wider) - SLOT_GAP).collect())
}

/// How many slots a page of a full bar holds (15 on the owner's bar).
pub fn per_page(dpi: Dpi, zone: i32) -> usize {
    usize::try_from(slot_room(dpi, zone, true) / dpi.min_step()).unwrap_or(0)
}

/// The left column of a slot's picture (`Dpi::icon` square) in a slot `w` wide holding `windows`
/// windows: centred in its frame (a stack's frame is narrower: `STACK_TWO`, `STACK_MORE`).
pub fn icon_x(dpi: Dpi, w: i32, windows: usize) -> i32 {
    (frame_w(w, windows) - dpi.icon()) / 2
}

/// The frame's width in a slot `w` wide holding `windows` windows.
fn frame_w(w: i32, windows: usize) -> i32 {
    match windows {
        0 | 1 => w,
        2 => w - STACK_TWO,
        _ => w - STACK_MORE,
    }
}

/// The layout of a bar `width` wide with `slots` program slots, `icons` notification icons and a
/// clock space `clock_space` wide: the slots narrowed to fit (`slot_widths`); if they cannot, as
/// a page (`layout_paged`).
pub fn layout(width: i32, slots: usize, icons: usize, clock_space: i32) -> Layout {
    layout_at(Dpi::P100, width, slots, icons, clock_space)
}

/// `layout` for a page of a full bar (100%).
pub fn layout_paged(width: i32, slots: usize, icons: usize, clock_space: i32) -> Layout {
    lay(Dpi::P100, width, slots, icons, clock_space, true, true, 0)
}

/// `layout` at the scale `dpi` (every length in the screen's own pixels).
pub fn layout_at(dpi: Dpi, width: i32, slots: usize, icons: usize, clock_space: i32) -> Layout {
    layout_with(dpi, width, slots, icons, clock_space, true, 0)
}

/// `layout_at` with the hidden-icons arrow shown or not (brief 125: not when no icon is hidden),
/// and the language button `language` columns wide (0: none).
pub fn layout_with(dpi: Dpi, width: i32, slots: usize, icons: usize, clock_space: i32, arrow: bool, language: i32) -> Layout {
    let unpaged = lay(dpi, width, 0, icons, clock_space, false, arrow, language);
    let paged = slot_widths(dpi, slot_room(dpi, unpaged.language.x, false), slots).is_none();
    lay(dpi, width, slots, icons, clock_space, paged, arrow, language)
}

/// `layout_paged` at the scale `dpi`: the page arrows shown, the slots in the paged room (a last
/// page of few slots at their full width).
pub fn layout_paged_at(dpi: Dpi, width: i32, slots: usize, icons: usize, clock_space: i32) -> Layout {
    lay(dpi, width, slots, icons, clock_space, true, true, 0)
}

/// `layout_paged_at` with the hidden-icons arrow shown or not (brief 125) and the language button.
pub fn layout_paged_with(dpi: Dpi, width: i32, slots: usize, icons: usize, clock_space: i32, arrow: bool, language: i32) -> Layout {
    lay(dpi, width, slots, icons, clock_space, true, arrow, language)
}

/// The column the box of hidden icons is centred on (brief 125): the middle of the arrow's
/// picture, from the zone's first column (at 100% the button's 21 framed columns: the zone + 10,
/// as on the owner's PC; elsewhere the theme picture's middle at its place).
pub const fn overflow_centre(dpi: Dpi, zone: i32) -> i32 {
    if dpi.quarters == 4 {
        return zone + 10;
    }
    let (pw, _, px, _) = dpi.arrow_picture();
    zone + px + (pw - 1) / 2
}

#[allow(clippy::too_many_arguments)]
fn lay(dpi: Dpi, width: i32, slots: usize, icons: usize, clock_space: i32, paged: bool, arrow_shown: bool, language: i32) -> Layout {
    let h = dpi.height();
    let show_desktop = Rect::new(width - SHOW_DESKTOP_W, 0, SHOW_DESKTOP_W, h);
    let last = width - SHOW_DESKTOP_W - 1; // the zone's last column
    let clock_first = last - clock_space + 1;
    // The last icon's right edge is the clock's gap before the clock's space.
    let icons_end = clock_first - dpi.clock_gap() + 1; // one past the last icon
    let n = icons as i32;
    // Without the arrow (nothing hidden, brief 125) the icons start where the arrow's button
    // ended, 3 columns into the zone (PROVISIONAL: no capture shows the bar without the arrow).
    let (icon, step) = (dpi.tray_icon(), dpi.tray_step());
    let tray_x = if arrow_shown { dpi.tray_x() } else { NO_ARROW_X };
    let zone = if n > 0 {
        icons_end - icon - step * (n - 1) - tray_x
    } else {
        // PROVISIONAL: no screenshot shows a bar without notification icons.
        icons_end - tray_x
    };
    let tray_icons = (0..n).map(|i| Rect::new(zone + tray_x + step * i, dpi.tray_y(), icon, icon)).collect();
    // The language button right before the zone: the slots' room ends before it.
    let band_end = zone - language;
    // More than a page holds (a caller's mistake): the narrowest slots, past the room.
    let widths = slot_widths(dpi, slot_room(dpi, band_end, paged), slots).unwrap_or_else(|| vec![dpi.min_step() - SLOT_GAP; slots]);
    let mut x = dpi.first_slot();
    let slots = widths
        .iter()
        .map(|&w| {
            let r = Rect::new(x, 0, w, h);
            x += w + SLOT_GAP;
            r
        })
        .collect();
    // The arrow: at 100% the measured 9x7 at +6, row 18; elsewhere the theme picture's own place.
    let arrow = if !arrow_shown {
        Rect::new(zone, 0, 0, 0)
    } else if dpi == Dpi::P100 {
        Rect::new(zone + ARROW_X, ARROW_Y, ARROW_W, ARROW_H)
    } else {
        let (pw, ph, px, py) = dpi.arrow_picture();
        Rect::new(zone + px, py, pw, ph)
    };
    Layout {
        pages: paged.then(|| Rect::new(band_end - PAGE_W, 0, PAGE_W, h)),
        width,
        zone,
        slots,
        arrow,
        // The button: from the zone to 3 columns before the first icon (24 at 100%).
        arrow_button: if arrow_shown { Rect::new(zone, 0, tray_x - 3, h) } else { Rect::new(zone, 0, 0, 0) },
        arrow_shown,
        tray_icons,
        clock: (clock_first, last),
        show_desktop,
        dpi,
        height: h,
        thick: 1,
        language: Rect::new(band_end, 0, language, h),
    }
}

/// Windows 7's language button (its language bar docked in the bar), measured on the VM's "FR"
/// over black and white backdrops at 96, 120, 144 and 192 dpi (168: its letters on the wallpaper,
/// the width between, PROVISIONAL): the band from the programs' band's end (its fade ends there)
/// to the zone, 35, 40, 47, 52, 58 wide; the letters' ink 11, 11, 12, 12, 13 in from its left,
/// their tops on rows 13, 17, 20, 23, 26. Under the pointer and pressed (96, 120, 144, 192 dpi;
/// 168 between): its box 7 in from the band's left, 20, 24, 28, 32, 36 wide and 26, 30, 34, 38,
/// 42 high (its top and bottom rows empty), centred in the bar's height less 4.
const LANGUAGE_FR_W: [i32; 5] = [35, 40, 47, 52, 58];
const LANGUAGE_INK_X: [i32; 5] = [11, 11, 12, 12, 13];
const LANGUAGE_TOP: [i32; 5] = [13, 17, 20, 23, 26];
const LANGUAGE_BOX_W: [i32; 5] = [20, 24, 28, 32, 36];
const LANGUAGE_BOX_H: [i32; 5] = [26, 30, 34, 38, 42];
const LANGUAGE_BOX_PIC: ArtPic = crate::art::pic_exactly::<{ 13 * 87 * 4 }>("seven/lang-button-1046-pm", Look::Win7);

/// The language button's box for its letters `text` (`language_w`'s band at `band`), in a bar
/// `h` high.
fn language_box(dpi: Dpi, font: &Font, text: &str, band: Rect) -> Rect {
    let (w, h) = (dpi.measured(LANGUAGE_BOX_W) + ink(font, text).1 - ink(font, "FR").1, dpi.measured(LANGUAGE_BOX_H));
    Rect::new(band.x + 7, (band.h - 4 - h) / 2, w, h)
}

/// Lays the language button's box `at` in its state `press`: picture 1046 as a nine-grid (sizing
/// margins 6, 6, 15, 13).
fn lay_language_box(fb: &mut Framebuffer, press: Press, at: Rect) {
    if press == Press::Normal {
        return;
    }
    for y in 0..at.h {
        let sy = press.index() * 29 + grid_index(y, at.h, 29, 15, 13);
        for x in 0..at.w {
            fb.over_premultiplied(at.x + x, at.y + y, px(LANGUAGE_BOX_PIC.bytes(), 13, grid_index(x, at.w, 13, 6, 6), sy));
        }
    }
}

/// `stretch_index`, and for a box narrower than its two margins Windows 7's rule (its 26 rows
/// at 96 dpi): the margins squeezed in proportion (the first rounded down), each by nearest
/// neighbour.
fn grid_index(d: i32, dn: i32, sn: i32, a: i32, b: i32) -> i32 {
    if dn >= a + b {
        return stretch_index(d, dn, sn, a, b);
    }
    let first = a * dn / (a + b);
    if d < first { (2 * d + 1) * a / (2 * first) } else { sn - b + (2 * (d - first) + 1) * b / (2 * (dn - first)) }
}

/// The language button's width for its letters `text` in `font` (the clock's letters): FR's
/// measured width, wider or narrower by the letters' ink (PROVISIONAL: only FR was seen).
pub fn language_w(dpi: Dpi, font: &Font, text: &str) -> i32 {
    dpi.measured(LANGUAGE_FR_W) + ink(font, text).1 - ink(font, "FR").1
}

/// Where the language button's letters `text` are drawn in `font` (the pen's column from the
/// button's left, the cell's top row).
pub fn language_letters_at(dpi: Dpi, font: &Font, text: &str) -> (i32, i32) {
    (dpi.measured(LANGUAGE_INK_X) - ink(font, text).0, dpi.measured(LANGUAGE_TOP) - ink_top(font, text))
}

/// The first row of the font's cell with ink in any of `text`'s letters.
fn ink_top(font: &Font, text: &str) -> i32 {
    let first = |ch| {
        let g = font.glyph(ch);
        (0..font.height).find(|&row| (0..g.ink_w).any(|c| g.ink[(row * g.ink_w + c) as usize]))
    };
    text.chars().filter_map(first).min().unwrap_or(0)
}

/// The left column of a line of letters `ink_w` wide, centred in the clock's space (the odd
/// column to the right: rounded down).
pub fn clock_line_x(clock: (i32, i32), ink_w: i32) -> i32 {
    clock.0 + (clock.1 - clock.0 + 1 - ink_w).div_euclid(2)
}

/// A stand-in for Windows' choice of the clock's width: the wider line's letters and 20 columns
/// (PROVISIONAL: the screenshots had 21 and 18).
pub fn clock_space_for(font: &Font, time: &str, date: &str) -> i32 {
    ink(font, time).1.max(ink(font, date).1) + 20
}

/// Where a line's ink starts relative to the pen, and how wide it is.
pub fn ink(font: &Font, text: &str) -> (i32, i32) {
    let (mut pen, mut left, mut right) = (0, i32::MAX, i32::MIN);
    for ch in text.chars() {
        let g = font.glyph(ch);
        if g.ink_w > 0 {
            left = left.min(pen + g.ink_x);
            right = right.max(pen + g.ink_x + g.ink_w);
        }
        pen += g.advance;
    }
    if left > right { (0, 0) } else { (left, right - left) }
}

/// The first row of the font's cell with ink in a digit (to put the digits' tops on a row).
fn digit_top(font: &Font) -> i32 {
    let g = font.glyph('0');
    (0..font.height).find(|&row| (0..g.ink_w).any(|c| g.ink[(row * g.ink_w + c) as usize])).unwrap_or(0)
}

// ---- the pictures ----

const FADE_PIC: ArtPic = crate::art::pic_exactly::<{ 40 * 40 * 4 }>("seven/bar-fade", Look::Win7);
const ZONE_PIC: ArtPic = crate::art::pic_exactly::<{ 40 * 4 }>("seven/bar-zone", Look::Win7);
const ORB_PIC: ArtPic = crate::art::pic_exactly::<{ 56 * 160 * 4 }>("seven/orb", Look::Win7);
const BUTTON_PIC: ArtPic = crate::art::pic_exactly::<{ 60 * 400 * 4 }>("seven/task-button-pm", Look::Win7);
const PROGRESS_GREEN_PIC: ArtPic = crate::art::pic_exactly::<{ 42 * 5 * 4 }>("seven/task-progress-green-pm", Look::Win7);
const PROGRESS_YELLOW_PIC: ArtPic = crate::art::pic_exactly::<{ 42 * 5 * 4 }>("seven/task-progress-yellow-pm", Look::Win7);
const PROGRESS_RED_PIC: ArtPic = crate::art::pic_exactly::<{ 42 * 5 * 4 }>("seven/task-progress-red-pm", Look::Win7);
const PROGRESS_MARQUEE_PIC: ArtPic = crate::art::pic_exactly::<{ 42 * 5 * 4 }>("seven/task-progress-marquee-pm", Look::Win7);
const EDGE_PIC: ArtPic = crate::art::pic_exactly::<{ 8 * 120 * 4 }>("seven/stack-edge-pm", Look::Win7);
const EDGE_FRONT_PIC: ArtPic = crate::art::pic_exactly::<{ 8 * 120 * 4 }>("seven/stack-edge-front-pm", Look::Win7);
const ARROW_BUTTON_PIC: ArtPic = crate::art::pic_exactly::<{ 24 * 160 * 4 }>("seven/tray-arrow-button", Look::Win7);
const PAGE_PIC: ArtPic = crate::art::pic_exactly::<{ 17 * 80 * 4 }>("seven/page-arrows", Look::Win7);
const ORB_125_PIC: ArtPic = crate::art::pic_exactly::<{ 66 * 198 * 4 }>("seven/orb-125-pm", Look::Win7);
const ORB_150_PIC: ArtPic = crate::art::pic_exactly::<{ 81 * 243 * 4 }>("seven/orb-150-pm", Look::Win7);
const ORB_200_PIC: ArtPic = crate::art::pic_exactly::<{ 106 * 318 * 4 }>("seven/orb-200-pm", Look::Win7);
const ARROW_120_PIC: ArtPic = crate::art::pic_exactly::<{ 25 * 72 * 4 }>("seven/tray-arrow-120-pm", Look::Win7);
const ARROW_144_PIC: ArtPic = crate::art::pic_exactly::<{ 29 * 84 * 4 }>("seven/tray-arrow-144-pm", Look::Win7);
const SHOW_PIC: ArtPic = crate::art::pic_exactly::<{ 15 * 120 * 4 }>("seven/show-desktop", Look::Win7);
// Aero's (the theme's composited parts, explorer.exe's orb at 100%, Show desktop from the
// captures over glass).
const AERO_BAR_PIC: ArtPic = crate::art::pic_exactly::<{ 3 * 4 }>("seven/aero-bar-845-pm", Look::Win7);
const AERO_BAND_PIC: ArtPic = crate::art::pic_exactly::<{ 79 * 3 * 4 }>("seven/aero-band-1028-pm", Look::Win7);
const AERO_SHOW_PIC: ArtPic = crate::art::pic_exactly::<{ 15 * 120 * 4 }>("seven/aero-show-desktop-pm", Look::Win7);
const ORB_100_PIC: ArtPic = crate::art::pic_exactly::<{ 54 * 162 * 4 }>("seven/orb-100-pm", Look::Win7);
const ARROW_96_PIC: ArtPic = crate::art::pic_exactly::<{ 21 * 60 * 4 }>("seven/tray-arrow-96-pm", Look::Win7);
const ARROW_OPEN_96_PIC: ArtPic = crate::art::pic_exactly::<{ 21 * 60 * 4 }>("seven/tray-arrow-open-96-pm", Look::Win7);
const TRAY_BOX_PIC: ArtPic = crate::art::pic_exactly::<{ 31 * 87 * 4 }>("seven/tray-box-1061-pm", Look::Win7);
const CLOCK_BOX_PIC: ArtPic = crate::art::pic_exactly::<{ 55 * 87 * 4 }>("seven/clock-box-1060-pm", Look::Win7);
// Windows 7's light over a button under the pointer (`Light`), measured: 121 x 80 cells of two
// bytes (the colour's share, the white's share plus 64, of 255), rows 0..39 the button's inside,
// 40..79 its 2-pixel rim, column 60 + k for a pixel k to the right of the light's middle.
const LIGHT_PIC: ArtPic = crate::art::pic_exactly::<{ 121 * 80 * 2 }>("seven/hot-light", Look::Win7);

/// Pixel (x, y) of an RGBA picture `w` wide, as 0xAARRGGBB.
fn px(rgba: impl AsRef<[u8]>, w: i32, x: i32, y: i32) -> u32 {
    let rgba = rgba.as_ref();
    let i = ((y * w + x) * 4) as usize;
    u32::from_be_bytes([rgba[i + 3], rgba[i], rgba[i + 1], rgba[i + 2]])
}

/// The source column (of `w`, margins `left` and `right` kept, the middle stretched) that column
/// `dx` of a destination `dw` wide is drawn from: each column from the source column under its
/// centre, as Windows stretches a theme picture (found on the owner's Start menu at two heights).
pub fn stretch_index(dx: i32, dw: i32, w: i32, left: i32, right: i32) -> i32 {
    if dx < left {
        dx
    } else if dx >= dw - right {
        w - (dw - dx)
    } else {
        let (sn, dn, k) = (i64::from(w - left - right), i64::from((dw - left - right).max(1)), i64::from(dx - left));
        left + ((2 * k * sn + sn) / (2 * dn)).min(sn - 1) as i32
    }
}

/// `stretch_index` with the margins drawn `t` times as wide (each of their columns repeated `t`
/// times, nearest neighbour): Bevel95's own "Thicker lines at larger sizes" (brief 120, step 4;
/// Windows 7 never did this). `t` 1 is `stretch_index`.
pub fn stretch_thick(dx: i32, dw: i32, w: i32, left: i32, right: i32, t: i32) -> i32 {
    if t <= 1 {
        return stretch_index(dx, dw, w, left, right);
    }
    let (l2, r2) = (left * t, right * t);
    if dx < l2 {
        (dx / t).min(w - 1)
    } else if dx >= dw - r2 {
        (w - right + (dx - (dw - r2)) / t).clamp(0, w - 1)
    } else {
        let (sn, dn, k) = (i64::from(w - left - right), i64::from((dw - l2 - r2).max(1)), i64::from(dx - l2));
        left + ((2 * k * sn + sn) / (2 * dn)).min(sn - 1) as i32
    }
}

/// How wide a one-pixel line of a theme picture's margins is drawn at `dpi` with Bevel95's own
/// option "Thicker lines at larger sizes" `on` (brief 120, step 4; the owner: "making the
/// two-edges 2x for anything say 1.5x and above"): 2 from 1.5, 3 from 3; 1 below 1.5 or off.
/// Windows 7 never did this: its lines stayed one pixel at every size.
pub const fn thick_lines(dpi: Dpi, on: bool) -> i32 {
    if !on {
        return 1;
    }
    match dpi.quarters() {
        12.. => 3,
        6.. => 2,
        _ => 1,
    }
}

/// The 100% picture's row (of 40) that row `y` of a bar `h` high is drawn from, the picture's
/// sizing margins `top` and `bottom` kept (the identity at 100%), drawn `t` times as thick.
fn row_of(y: i32, h: i32, top: i32, bottom: i32, t: i32) -> i32 {
    stretch_thick(y, h, HEIGHT, top, bottom, t)
}

/// Lays state `state` (1-based, 40 rows each) of a premultiplied picture `w` wide, stretched to
/// `dw` columns and `h` rows with margins of 3 (the theme's sizing margins: nearest, as Windows
/// does at every scale, found exact at 125% and 150%; `t` times as thick: `thick_lines`), over
/// `fb` at (x, 0).
#[allow(clippy::too_many_arguments)]
fn lay_stretched(fb: &mut Framebuffer, pic: ArtPic, w: i32, state: i32, x: i32, dw: i32, h: i32, t: i32) {
    let pic = pic.bytes();
    for y in 0..h {
        let sy = (state - 1) * HEIGHT + row_of(y, h, 3, 3, t);
        for dx in 0..dw {
            let sx = stretch_thick(dx, dw, w, 3, 3, t);
            fb.over_premultiplied(x + dx, y, px(pic, w, sx, sy));
        }
    }
}

/// Lays state `press` of a notification box picture `w` wide (TrayNotify's: 3 states of 29 rows,
/// sizing margins 2, 2, 14, 14, kept as they are at every scale: measured at 150%), `lit` of 255
/// of it, stretched over `at`; normal is empty.
fn lay_box(fb: &mut Framebuffer, pic: ArtPic, w: i32, press: Press, lit: u8, at: Rect, t: i32) {
    if press == Press::Normal {
        return;
    }
    for y in 0..at.h {
        let sy = press.index() * 29 + stretch_index(y, at.h, 29, 14, 14);
        for x in 0..at.w {
            fb.over_premultiplied(at.x + x, at.y + y, mix(0, px(pic.bytes(), w, stretch_thick(x, at.w, w, 2, 2, t), sy), lit));
        }
    }
}

/// Draws `icon` centred in the `side` square at (x, y) (a smaller picture is not enlarged).
fn draw_centred(fb: &mut Framebuffer, icon: &Icon, x: i32, y: i32, side: i32) {
    fb.draw_icon(icon, x + (side - icon.width) / 2, y + (side - icon.height) / 2);
}

/// Lays `light` over a button `w` wide and `h` high at column `x0` (under its frame): the light
/// measured at 100%, its distances and middle rows stretched at other scales.
fn paint_light(fb: &mut Framebuffer, dpi: Dpi, light: Light, x0: i32, w: i32, h: i32) {
    let table = LIGHT_PIC.bytes();
    let q = dpi.quarters();
    let middle = light.x - x0 + 2 * q / 4;
    let lit = i32::from(light.lit);
    let colour = [(light.colour >> 16) & 0xFF, (light.colour >> 8) & 0xFF, light.colour & 0xFF].map(|c| c as i32);
    for y in 1..h - 1 {
        // Rows 1, 2 and the last two are the rim's, as measured; the rows between are stretched.
        let sy = if y < 3 { y } else if y >= h - 3 { 40 - (h - y) } else { 3 + (y - 3) * 33 / (h - 7).max(1) };
        for x in 1..w - 1 {
            if (x == 1 || x == w - 2) && (y == 1 || y == h - 2) {
                continue;
            }
            let rim = x < 3 || x >= w - 3 || y < 3 || y >= h - 3;
            let k = ((x - middle) * 4 / q).clamp(-60, 60);
            let i = ((if rim { 40 + sy } else { sy }) * 121 + 60 + k) as usize * 2;
            let tint = (i32::from(table[i]) * lit + 127) / 255;
            let white = ((i32::from(table[i + 1]) - 64) * lit + 127).div_euclid(255);
            let dst = fb.get(x0 + x, y);
            let channel = |c: i32, shift: u32| {
                let d = ((dst >> shift) & 0xFF) as i32;
                ((d * (255 - tint - white) + c * tint + 255 * white + 127) / 255).clamp(0, 255) as u32
            };
            fb.set(x0 + x, y, 0xFF00_0000 | channel(colour[0], 16) << 16 | channel(colour[1], 8) << 8 | channel(colour[2], 0));
        }
    }
}

/// Lays a program's progress (`Progress`) over a button `w` wide and `h` high at column `x0`, under
/// its light and frame (measured on the contributor's VM at 100% and 125%): the theme's 42x5 picture,
/// its rows stretched (margins 2, 2), its columns over round(w x done / 65534), at least 4, wide
/// (a fill narrower than the picture's side margins is them, ending at the fill's end); the marquee
/// as wide as the button, crossing it from outside left to outside right every 1500 ms.
fn paint_progress(fb: &mut Framebuffer, progress: Progress, x0: i32, w: i32, h: i32) {
    let (pic, left, right, done) = match progress {
        Progress::Normal(v) => (PROGRESS_GREEN_PIC, 2, 3, v),
        Progress::Error(v) => (PROGRESS_RED_PIC, 2, 3, v),
        Progress::Paused(v) => (PROGRESS_YELLOW_PIC, 2, 2, v),
        Progress::Indeterminate(_) => (PROGRESS_MARQUEE_PIC, 0, 0, 0),
    };
    let (x, fill) = match progress {
        Progress::Indeterminate(ms) => ((ms % 1500) as i32 * 2 * w / 1500 - w, w),
        _ => {
            let fill = ((i64::from(w) * i64::from(done) + 32767) / 65534).max(4) as i32;
            (fill - fill.max(left + right), fill.max(left + right))
        }
    };
    for y in 0..h {
        let sy = stretch_index(y, h, 5, 2, 2);
        for dx in (-x).max(0)..fill.min(w - x) {
            fb.over_premultiplied(x0 + x + dx, y, px(pic.bytes(), 42, stretch_index(dx, fill, 42, left, right), sy));
        }
    }
}

/// Paints a program slot in `r` (its progress, a flashing one's orange, its light, its frame, a
/// stack's edge, its picture).
fn paint_slot(fb: &mut Framebuffer, dpi: Dpi, slot: &Slot, r: Rect, t: i32) {
    let frame_w = frame_w(r.w, slot.windows);
    if let Some(progress) = slot.progress {
        paint_progress(fb, progress, r.x, frame_w, r.h);
    }
    if let Some((orange, lit)) = slot.flash.map(flash_look) {
        // The orange under the running frame, its light between (no light from the pointer).
        for y in 0..r.h {
            let sy = 6 * HEIGHT + row_of(y, r.h, 3, 3, t);
            for dx in 0..frame_w {
                fb.over_premultiplied(r.x + dx, y, mix(0, px(BUTTON_PIC.bytes(), SLOT_W, stretch_thick(dx, frame_w, SLOT_W, 3, 3, t), sy), orange));
            }
        }
        // Its middle one column right of the button's (measured at 100%).
        paint_light(fb, dpi, Light { x: r.x + frame_w / 2 - 1, colour: FLASH_LIGHT, lit }, r.x, frame_w, r.h);
    } else if let Some(light) = slot.light {
        paint_light(fb, dpi, light, r.x, frame_w, r.h);
    }
    if let Some(state) = slot.frame_state() {
        lay_stretched(fb, BUTTON_PIC, SLOT_W, state, r.x, frame_w, r.h, t);
    } else if slot.launch > 0 {
        // The launch feedback: the frame in front, faded (`launch_look`).
        for y in 0..r.h {
            let sy = 3 * HEIGHT + row_of(y, r.h, 3, 3, t);
            for dx in 0..frame_w {
                fb.over_premultiplied(r.x + dx, y, mix(0, px(BUTTON_PIC.bytes(), SLOT_W, stretch_thick(dx, frame_w, SLOT_W, 3, 3, t), sy), slot.launch));
            }
        }
    }
    if slot.windows >= 2 {
        let edge = if slot.windows == 2 { 2 } else { 3 };
        // The program in front has the theme's other edge (1023; found on the owner's PC); under
        // the pointer too (PROVISIONAL: the light Windows adds there hides it in the captures).
        // Above 100% stretched with its own margins, its width as it is.
        let pic = (if slot.kind == SlotKind::Front || slot.hot { EDGE_FRONT_PIC } else { EDGE_PIC }).bytes();
        for y in 0..r.h {
            // The theme's sizing margins for the edge (TaskBand2 parts 13, 14): top 4, bottom 35.
            let sy = (edge - 1) * HEIGHT + row_of(y, r.h, 4, 35, t);
            for x in 0..STACK_EDGE_W {
                fb.over_premultiplied(r.x + frame_w + x, y, px(pic, STACK_EDGE_W, x, sy));
            }
        }
    }
    if let Some(icon) = &slot.icon {
        let side = dpi.icon();
        draw_centred(fb, icon, r.x + icon_x(dpi, r.w, slot.windows), r.y + (r.h - side) / 2, side);
    }
}

/// The bar's background color at column `x`, row `y` (the fill with its zones and fades, the two
/// top lines, Show desktop). Above 100% the rows below the two top lines are the 100% third row
/// (the theme's fills are 3 rows high: the captures at 125% and 150% agree), Show desktop is
/// stretched with its sizing margins (top 15, bottom 2).
pub fn background(l: &Layout, x: i32, y: i32) -> u32 {
    if x >= l.show_desktop.x {
        return px(SHOW_PIC, SHOW_DESKTOP_W, (x - l.show_desktop.x).min(SHOW_DESKTOP_W - 1), row_of(y, l.height, 15, 2, l.thick));
    }
    // (the two top lines `thick` rows each with "Thicker lines at larger sizes")
    let y = if l.dpi == Dpi::P100 {
        y
    } else if y < 2 * l.thick {
        y / l.thick
    } else {
        2
    };
    let left_end = l.dpi.left_zone_end();
    // (the programs' band ends at the language button, which stands on the zone's own colour)
    let band_end = l.language.x;
    if x <= left_end || x >= band_end {
        return px(ZONE_PIC, 1, 0, y);
    }
    if x <= left_end + FADE {
        // the left fade is the right one mirrored
        return px(FADE_PIC, 40, FADE - (x - left_end - 1), y);
    }
    if x >= band_end - FADE {
        return px(FADE_PIC, 40, x - (band_end - 40), y);
    }
    px(FADE_PIC, 40, 0, y)
}

/// Aero's pictures over the glass at column `x`, row `y`, premultiplied: the theme's composited
/// bar (845) at the zones, its composited band (1028: the same two top lines, its fill clear in
/// the middle and darker toward the zones over 39 columns each side) between them; Show desktop
/// at the end. Rows as `background`'s; the captures over black and white agree to the unit.
pub fn aero_overlay(l: &Layout, x: i32, y: i32) -> u32 {
    if x >= l.show_desktop.x {
        return px(AERO_SHOW_PIC, SHOW_DESKTOP_W, (x - l.show_desktop.x).min(SHOW_DESKTOP_W - 1), row_of(y, l.height, 15, 2, l.thick));
    }
    let row = if y < 2 * l.thick { y / l.thick } else { 2 };
    let left_end = l.dpi.left_zone_end();
    if x <= left_end || x >= l.language.x {
        return px(AERO_BAR_PIC, 1, 0, row);
    }
    px(AERO_BAND_PIC, 79, stretch_index(x - left_end - 1, l.language.x - left_end - 1, 79, FADE, FADE), row)
}

/// The orb's premultiplied picture (side, bytes), where explorer.exe's bitmap is drawn: above
/// 100%, and at 100% under Aero (6805; Basic's is cut from its captures).
fn orb_picture(dpi: Dpi, aero: bool) -> Option<(i32, &'static [u8])> {
    match dpi.orb_side() {
        106 => Some((106, ORB_200_PIC.bytes())),
        81 => Some((81, ORB_150_PIC.bytes())),
        66 => Some((66, ORB_125_PIC.bytes())),
        54 if aero => Some((54, ORB_100_PIC.bytes())),
        _ => None,
    }
}

/// Paints the bar into `fb` (at least `l.width` x `l.height`) at the layout's scale. `font` draws
/// the clock.
pub fn paint(fb: &mut Framebuffer, bar: &SevenBar, l: &Layout, font: &Font) {
    let h = l.height;
    let show = bar.show_desktop.index() * HEIGHT;
    if let Some(glass) = &bar.glass {
        for y in 0..h {
            for x in 0..l.width {
                fb.set(x, y, if x < glass.width && y < glass.height { glass.get(x, y) } else { 0xFF00_0000 });
                if x < l.show_desktop.x {
                    fb.over_premultiplied(x, y, aero_overlay(l, x, y));
                } else {
                    let sx = x - l.show_desktop.x;
                    fb.over_premultiplied(x, y, px(AERO_SHOW_PIC, SHOW_DESKTOP_W, sx.min(SHOW_DESKTOP_W - 1), show + row_of(y, h, 15, 2, l.thick)));
                }
            }
        }
    } else {
        for y in 0..h {
            for x in 0..l.width {
                fb.set(x, y, background(l, x, y));
            }
        }
        for y in 0..h {
            for x in 0..SHOW_DESKTOP_W {
                fb.set(l.show_desktop.x + x, y, px(SHOW_PIC, SHOW_DESKTOP_W, x, show + row_of(y, h, 15, 2, l.thick)));
            }
        }
    }
    match orb_picture(l.dpi, bar.glass.is_some()) {
        None => {
            let (orb_row, glow) = match bar.orb {
                Orb::Normal => (0, None),
                Orb::MenuOpen => (1, None),
                Orb::Hot => (2, None),
                Orb::Pressed => (3, None),
                Orb::Glowing(n) => (0, Some(n)),
            };
            for y in 0..HEIGHT {
                for x in 0..ORB_W {
                    let c = px(ORB_PIC, ORB_W, x, HEIGHT * orb_row + y);
                    fb.set(x, y, glow.map_or(c, |n| mix(c, px(ORB_PIC, ORB_W, x, 2 * HEIGHT + y), n)));
                }
            }
        }
        Some((side, pic)) => {
            // explorer.exe's bitmap: normal, under the pointer, pressed (the menu open shows as
            // pressed, as at 100%); centred on the bar, the odd row above (the owner's captures:
            // 9 rows above a 48 bar, 13 above a 56 one), overhanging: only the bar's part drawn.
            let (state, glow) = match bar.orb {
                Orb::Normal => (0, None),
                Orb::Hot => (1, None),
                Orb::Pressed | Orb::MenuOpen => (2, None),
                Orb::Glowing(n) => (0, Some(n)),
            };
            let top = -(side - h + 1) / 2;
            for y in 0..h {
                let sy = y - top;
                if !(0..side).contains(&sy) {
                    continue;
                }
                for x in 0..side {
                    let c = px(pic, side, x, state * side + sy);
                    fb.over_premultiplied(x, y, glow.map_or(c, |n| mix(c, px(pic, side, x, side + sy), n)));
                }
            }
        }
    }
    for (slot, r) in bar.slots.iter().zip(&l.slots) {
        paint_slot(fb, l.dpi, slot, *r, l.thick);
    }
    if let Some(p) = l.pages {
        // Above 100% stretched to the height (PROVISIONAL: no capture shows a full bar there).
        let row = if bar.pages == Press::Normal { 0 } else { HEIGHT };
        for y in 0..h {
            for x in 0..PAGE_W {
                fb.set(p.x + x, y, px(PAGE_PIC, PAGE_W, x, row + row_of(y, h, 3, 3, l.thick)));
            }
        }
    }
    let dpi = l.dpi;
    // (the box open: the button's fourth state at 100%, pressed elsewhere)
    let arrow = match (bar.arrow_open, dpi == Dpi::P100) {
        (true, true) => 3,
        (true, false) => Press::Pressed.index(),
        _ => bar.arrow.index(),
    };
    // (nothing hidden: no arrow, brief 125)
    if l.arrow_shown && dpi == Dpi::P100 && bar.glass.is_some() {
        // Aero: the theme's own button over the glass (TrayNotifyHoriz::Button 1062, or
        // TrayNotifyHorizOpen's 1066 while the box is open: normal, under the pointer, pressed),
        // its arrow at the arrow's place (found over the captures to the unit).
        let pic = (if bar.arrow_open { ARROW_OPEN_96_PIC } else { ARROW_96_PIC }).bytes();
        let state = bar.arrow.index();
        for y in 0..20 {
            for x in 0..21 {
                fb.over_premultiplied(l.arrow.x - 6 + x, l.arrow.y - 7 + y, px(pic, 21, x, state * 20 + y));
            }
        }
    } else if l.arrow_shown && dpi == Dpi::P100 {
        for y in 0..HEIGHT {
            for x in 0..ARROW_BUTTON_W {
                fb.set(l.arrow_button.x + x, y, px(ARROW_BUTTON_PIC, ARROW_BUTTON_W, x, arrow * HEIGHT + y));
            }
        }
    } else if l.arrow_shown {
        // The theme's own picture for the DPI, unscaled (under the pointer and pressed: its own
        // states, PROVISIONAL: no capture at these scales shows them). At 100% with no 96-DPI
        // picture cut (1062 is the capture's button): only 125% takes 1063.
        let (pw, ph, ..) = dpi.arrow_picture();
        let pic = (if pw == 25 { ARROW_120_PIC } else { ARROW_144_PIC }).bytes();
        for y in 0..ph {
            for x in 0..pw {
                fb.over_premultiplied(l.arrow.x + x, l.arrow.y + y, px(pic, pw, x, arrow * ph + y));
            }
        }
    }
    // Under the pointer each notification icon and the clock has the theme's box, under the icon
    // and the letters: as wide as the icon's step (the icon in its middle) and as the clock's
    // space, from a row of 2 a 100% (rounded down) to the bottom (measured exact at 100% and 150%,
    // as at 125%; PROVISIONAL above).
    let top = l.dpi.quarters() / 2;
    for (&(press, lit), r) in bar.tray_boxes.iter().zip(&l.tray_icons) {
        lay_box(fb, TRAY_BOX_PIC, 31, press, lit, Rect::new(r.x - r.w / 4, top, r.w * 3 / 2, h - top), l.thick);
    }
    lay_box(fb, CLOCK_BOX_PIC, 55, bar.clock_box, 255, Rect::new(l.clock.0, top, l.clock.1 - l.clock.0 + 1, h - top), l.thick);
    // The language button: under the pointer or pressed, its box; its letters white, at their
    // measured place (in Segoe UI 9 pt with ClearType: Windows 7's a row or two shorter,
    // PROVISIONAL).
    if l.language.w > 0 {
        let b = l.language;
        lay_language_box(fb, bar.language_box, language_box(dpi, font, &bar.language, b));
        let (x, y) = language_letters_at(dpi, font, &bar.language);
        font.draw(fb, b.x + x, y, &bar.language, CLOCK_COLOR);
    }
    // Each notification icon at the scale's size (16, 20, 24, 28, 32: Windows 7's own, scales.md),
    // from the program's own picture (handed at its own size: shrunk by averaging; a 16 enlarged
    // the same way, area by area, never nearest; brief 120, the owner's tiny icons at 1.5).
    for (icon, r) in bar.tray_icons.iter().zip(&l.tray_icons) {
        if icon.width == r.w && icon.height == r.h {
            draw_centred(fb, icon, r.x, r.y, r.w);
        } else {
            draw_centred(fb, &icon.downscaled(r.w), r.x, r.y, r.w);
        }
    }
    // The clock's two lines at their measured rows, in Windows 7's own letters (brief 120): each
    // line's pen width (the sum of its advances, as Windows' DT_CENTER measures it) centred in the
    // clock's space less a column a quarter above 100%, the odd column to the left; with the stand-in
    // letters, as before, by the ink.
    let top = digit_top(font);
    let (time_top, date_top) = dpi.clock_rows();
    for (text, row) in [(&bar.time, time_top), (&bar.date, date_top)] {
        let x = if font.is_smooth() {
            // (Windows keeps a column at the right per quarter above 100%: measured at 125..200%.)
            l.clock.0 + (l.clock.1 - l.clock.0 + 1 - (dpi.quarters() - 4) - font.measure(text)).div_euclid(2)
        } else {
            let (ink_x, ink_w) = ink(font, text);
            clock_line_x(l.clock, ink_w) - ink_x
        };
        font.draw(fb, x, row - top, text, CLOCK_COLOR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_60_wide_62_apart_from_59() {
        let l = layout(1920, 6, 4, 79);
        let xs: Vec<i32> = l.slots.iter().map(|r| r.x).collect();
        assert_eq!(xs, [59, 121, 183, 245, 307, 369]);
        assert!(l.slots.iter().all(|r| (r.w, r.h, r.y) == (60, 40, 0)));
    }

    /// Brief 116, the owner's full bar (1024 wide, two icons, zone 864): 12 slots stay 60 wide;
    /// 14 share 804 columns as 6 of 58 and 8 of 57 (task-bar-filling-16), 15 as 9 of 54 and 6 of
    /// 53 (-17), 16 as 4 of 51 and 12 of 50 (-19); 17 do not fit: pages of 15, in 787 columns as 7
    /// of 53 and 8 of 52 (-21), the arrows at 847..863; a last page at the full 60 (task-bar-full).
    #[test]
    fn a_full_bar_narrows_then_pages() {
        let zone = layout(1024, 0, 2, 70).zone;
        let p = Dpi::P100;
        assert_eq!((zone, slot_room(p, zone, false), slot_room(p, zone, true), per_page(p, zone)), (864, 804, 787, 15));
        let steps = |l: &Layout| l.slots.windows(2).map(|w| w[1].x - w[0].x).collect::<Vec<_>>();
        let l = layout(1024, 12, 2, 70);
        assert!(l.pages.is_none() && l.slots.iter().all(|r| r.w == 60));
        let l = layout(1024, 14, 2, 70);
        assert_eq!(steps(&l), [58, 58, 58, 58, 58, 58, 57, 57, 57, 57, 57, 57, 57]);
        assert_eq!(l.slots[13].right(), 861);
        let l = layout(1024, 15, 2, 70);
        assert_eq!(steps(&l).iter().filter(|&&s| s == 54).count(), 9);
        assert!(l.pages.is_none());
        let l = layout(1024, 16, 2, 70);
        assert!(l.pages.is_none() && l.slots.iter().filter(|r| r.w == 49).count() == 4 && l.slots.iter().all(|r| r.w == 48 || r.w == 49));
        assert_eq!(slot_widths(p, 804, 17), None);
        let l = layout_paged(1024, 15, 2, 70);
        assert_eq!(l.pages, Some(Rect::new(847, 0, 17, 40)));
        assert_eq!(steps(&l), [53, 53, 53, 53, 53, 53, 53, 52, 52, 52, 52, 52, 52, 52]);
        assert!(l.slots[14].right() < 847);
        let l = layout_paged(1024, 2, 2, 70);
        assert!(l.slots.iter().all(|r| r.w == 60) && l.pages.is_some());
        // The picture stays centred in its frame.
        assert_eq!((icon_x(p, 60, 1), icon_x(p, 48, 1), icon_x(p, 60, 2), icon_x(p, 60, 3)), (14, 8, 11, 10));
        // No room: nothing fits, nothing fails.
        assert_eq!(slot_widths(p, -40, 1), None);
        assert_eq!(per_page(p, 40), 0);
    }

    /// Brief 116, step 5: the bar at 125% and 150% as on the owner's PC (1024 wide): 48 and 56
    /// high, the left zone to 67 and 82, slots 68 and 76 wide from 71 and 86 (the running Explorer,
    /// second, at 141 and 164), the notification icons 20 and 24 square 30 and 36 apart from the
    /// zone + 38 and + 52, a row below centre (15 and 17), the arrow's picture at + 3 and + 7.
    #[test]
    fn the_bar_at_125_and_150_percent() {
        for (dpi, h, slot, second, zone_end, icon_x0, icon_y, arrow_x) in
            [(Dpi::P125, 48, 68, 141, 67, 38, 15, 3), (Dpi::P150, 56, 76, 164, 82, 52, 17, 7)]
        {
            let l = layout_at(dpi, 1024, 3, 2, 80);
            assert_eq!((l.height, dpi.left_zone_end()), (h, zone_end));
            assert_eq!(l.slots[1], Rect::new(second, 0, slot, h));
            assert_eq!(l.tray_icons[0].x - l.zone, icon_x0);
            assert_eq!(l.tray_icons[0].y, icon_y);
            assert_eq!(l.tray_icons[1].x - l.tray_icons[0].x, dpi.tray_icon() * 3 / 2);
            assert_eq!(l.arrow.x - l.zone, arrow_x);
            assert_eq!(l.show_desktop, Rect::new(1009, 0, 15, h));
        }
        assert_eq!(Dpi::from_quarters(5), Some(Dpi::P125));
        // Brief 118: every size Bevel95 offers is a scale (175% takes the 150% orb).
        assert_eq!(Dpi::from_quarters(7), Some(Dpi::P175));
        assert_eq!((Dpi::P175.orb_side(), Dpi::P175.height(), Dpi::P175.slot_w(), Dpi::P175.tray_icon()), (81, 64, 84, 28));
        assert_eq!((Dpi::from_quarters(3), Dpi::from_quarters(33)), (None, None));
        assert_eq!(Dpi::from_quarters(12).map(|d| (d.height(), d.orb_side(), d.tray_x())), Some((104, 106, 100)));
        // At 100% every rule gives the measured 100% bar.
        assert_eq!(layout_at(Dpi::P100, 1024, 3, 2, 70), layout(1024, 3, 2, 70));
    }

    /// 2026-12-08: above 2 the 7 style is a measured size's picture enlarged; up to 2 Windows 7's
    /// own drawing, not enlarged.
    #[test]
    fn above_two_a_measured_size_is_enlarged() {
        use crate::scale::{Scale, Way};
        for q in 4..=8 {
            assert_eq!(enlarged(q), (Dpi::from_quarters(q).unwrap(), Scale::ONE), "{q}");
        }
        let table = [
            (9, Dpi::P150, 6),   // 2.25 = 1.5 x 1.5, the even way
            (10, Dpi::P125, 8),  // 2.5 = 1.25 x 2
            (11, Dpi::P100, 11), // 2.75 = 1 x 2.75, the even way
            (12, Dpi::P150, 8),  // 3 = 1.5 x 2
            (13, Dpi::P100, 13), // 3.25 = 1 x 3.25, the even way
            (14, Dpi::P175, 8),  // 3.5 = 1.75 x 2
            (15, Dpi::P125, 12), // 3.75 = 1.25 x 3
            (16, Dpi::P200, 8),  // 4 = 2 x 2
            (24, Dpi::P200, 12), // 6 = 2 x 3
            (32, Dpi::P200, 16), // 8 = 2 x 4
        ];
        for (q, base, factor) in table {
            let (d, f) = enlarged(q);
            assert_eq!((d, f.quarters()), (base, factor), "{q}");
            assert_eq!(d.quarters() * f.quarters(), q * 4, "{q}: the measured size times the factor is the size");
            if !f.is_whole() {
                assert_eq!(f.way, Way::Even);
            }
        }
        for q in 9..=32 {
            let (d, f) = enlarged(q);
            assert!(d.quarters() <= 8 && d.quarters() * f.quarters() == q * 4, "{q}");
        }
    }

    #[test]
    fn the_notification_area_and_its_fade_follow_the_screenshots() {
        // [A]: 1920 wide, four icons, clock space 79: the zone starts at 1703, its fade 1664..1702
        let a = layout(1920, 6, 4, 79);
        assert_eq!(a.zone, 1703);
        assert_eq!(a.arrow, Rect::new(1709, 18, 9, 7));
        assert_eq!(a.tray_icons.iter().map(|r| r.x).collect::<Vec<_>>(), [1730, 1754, 1778, 1802]);
        assert_eq!(a.clock, (1826, 1904));
        assert_eq!(a.show_desktop, Rect::new(1905, 0, 15, 40));
        // [B]: 1440 wide, two icons, clock space 70: the zone starts at 1280
        let b = layout(1440, 4, 2, 70);
        assert_eq!(b.zone, 1280);
        assert_eq!(b.tray_icons.iter().map(|r| r.x).collect::<Vec<_>>(), [1307, 1331]);
        assert_eq!(b.clock, (1355, 1424));
        // the fade's first column moves with the zone
        let fade_start =
            |l: &Layout| (0..l.width).find(|&x| x > 94 && background(l, x, 20) != background(l, 500, 20)).unwrap();
        assert_eq!(fade_start(&a), 1703 - 39);
        assert_eq!(fade_start(&b), 1280 - 39);
    }

    #[test]
    fn the_clock_centres_each_line_rounding_down() {
        // even remainder: [B]'s date, 52 wide in 1355..1424 (70): 9 on each side
        assert_eq!(clock_line_x((1355, 1424), 52), 1364);
        // odd remainder: [A]'s date, 58 wide in 1826..1904 (79): 10 left, 11 right
        assert_eq!(clock_line_x((1826, 1904), 58), 1836);
        // the times: [A] 27 wide, [B] 43 wide
        assert_eq!(clock_line_x((1826, 1904), 27), 1852);
        assert_eq!(clock_line_x((1355, 1424), 43), 1368);
    }

    #[test]
    fn the_ends_are_darker_and_the_middle_is_the_body() {
        let l = layout(1024, 3, 2, 70);
        let body = background(&l, 500, 20);
        assert_eq!(body & 0xFF_FFFF, 0xA7C0DC);
        assert_eq!(background(&l, 10, 20) & 0xFF_FFFF, 0x8194AA);
        assert_eq!(background(&l, l.zone, 20) & 0xFF_FFFF, 0x8194AA);
        assert_eq!(background(&l, 500, 0) & 0xFF_FFFF, 0x434D58);
        assert_eq!(background(&l, 500, 1) & 0xFF_FFFF, 0xCAD9EA);
        // the left fade mirrors the right one
        for i in 0..FADE {
            assert_eq!(background(&l, LEFT_ZONE_END + 1 + i, 20), background(&l, l.zone - 1 - i, 20));
        }
    }

    /// The owner's fault of 2026-11-26 (tiny notification icons at 1.5): each icon fills its box,
    /// 16, 20, 24, 28, 32 at 100..200%, whether the program handed a larger picture (shrunk) or a
    /// 16 (enlarged), never drawn at 16 in the middle of a larger box.
    #[test]
    fn notification_icons_take_the_scales_size() {
        let full = |side: i32| Icon { width: side, height: side, pixels: vec![0xFF20_6040; (side * side) as usize] };
        for (q, want) in [(4, 16), (5, 20), (6, 24), (7, 28), (8, 32)] {
            let dpi = Dpi::from_quarters(q).unwrap();
            assert_eq!(dpi.tray_icon(), want);
            for given in [16, 32, 48] {
                let bar = SevenBar { tray_icons: vec![full(given)], clock_space: 70, ..SevenBar::default() };
                let l = layout_at(dpi, 1024, 0, 1, 70);
                let mut fb = Framebuffer::new(1024, l.height, 0xFF00_0000);
                paint(&mut fb, &bar, &l, dpi.letters(false));
                let r = l.tray_icons[0];
                assert_eq!((r.w, r.h), (want, want));
                let drawn = (0..l.height).flat_map(|y| (0..1024).map(move |x| (x, y))).filter(|&(x, y)| fb.get(x, y) & 0xFF_FFFF == 0x20_6040).count();
                assert_eq!(drawn as i32, want * want, "{q} quarters, a {given} picture");
            }
        }
    }

    /// A notification icon's box under the pointer stands from row 2 at 100% and row 3 at 150%
    /// (its picture's first two rows are empty, so it shows from rows 4 and 5), the icon's step
    /// wide with the icon in its middle (measured on Windows 7 at both, 2026-12-08).
    #[test]
    fn the_notification_box_takes_the_scales_place() {
        for (dpi, first_row, step) in [(Dpi::P100, 4, 24), (Dpi::P150, 5, 36)] {
            let l = layout_at(dpi, 1024, 0, 1, 70);
            let bar = SevenBar { tray_icons: vec![Icon { width: 16, height: 16, pixels: vec![0; 256] }], clock_space: 70, ..SevenBar::default() };
            let painted = |boxes: Vec<(Press, u8)>| {
                let mut fb = Framebuffer::new(1024, l.height, 0xFF00_0000);
                paint(&mut fb, &SevenBar { tray_boxes: boxes, ..bar.clone() }, &l, dpi.letters(false));
                fb
            };
            let (off, on) = (painted(vec![]), painted(vec![(Press::Hot, 255)]));
            let changed: Vec<(i32, i32)> = (0..l.height).flat_map(|y| (0..1024).map(move |x| (x, y))).filter(|&(x, y)| off.get(x, y) != on.get(x, y)).collect();
            let r = l.tray_icons[0];
            assert_eq!(changed.iter().map(|p| p.1).min(), Some(first_row), "{dpi:?}");
            assert_eq!((changed.iter().map(|p| p.0).min(), changed.iter().map(|p| p.0).max()), (Some(r.x - r.w / 4), Some(r.x - r.w / 4 + step - 1)), "{dpi:?}");
        }
    }

    /// Brief 120, step 4: "Thicker lines at larger sizes" doubles a margin's columns from 1.5 and
    /// triples them from 3, the middle stretched as before; off, or below 1.5, Windows 7's own rule.
    #[test]
    fn thicker_lines_double_the_margins() {
        assert_eq!((thick_lines(Dpi::P125, true), thick_lines(Dpi::P150, true), thick_lines(Dpi::P200, true)), (1, 2, 2));
        assert_eq!((thick_lines(Dpi::from_quarters(12).unwrap(), true), thick_lines(Dpi::P200, false)), (3, 1));
        let cols: Vec<i32> = (0..12).map(|x| stretch_thick(x, 12, 5, 1, 1, 2)).collect();
        assert_eq!(cols, [0, 0, 1, 1, 1, 2, 2, 3, 3, 3, 4, 4]);
        for x in 0..20 {
            assert_eq!(stretch_thick(x, 20, 9, 3, 2, 1), stretch_index(x, 20, 9, 3, 2));
        }
    }

    /// The light's colour from a picture, as measured on the contributor's VM: a plain colour as it is
    /// (its channels at least 49 apart), grey and pixels not quite opaque left out (none left:
    /// the light blue), the fullest group's average, the first group on a tie.
    #[test]
    fn the_light_takes_the_pictures_colour() {
        let icon = |parts: &[(usize, u32)]| Icon { width: 32, height: 32, pixels: parts.iter().flat_map(|&(n, c)| std::iter::repeat_n(c, n)).collect() };
        assert_eq!(hot_colour(&icon(&[(1024, 0xFFC8_6432)])), 0xC86432);
        assert_eq!(hot_colour(&icon(&[(1024, 0xFF64_6495)])), 0x646495, "49 apart counts");
        assert_eq!(hot_colour(&icon(&[(1024, 0xFF64_6494)])), HOT_DEFAULT, "48 apart does not");
        assert_eq!(hot_colour(&icon(&[(1024, 0xFEFF_0000)])), HOT_DEFAULT, "nor a pixel not quite opaque");
        assert_eq!(hot_colour(&icon(&[(256, 0xFFFF_0000), (768, 0xFF80_8080)])), 0xFF0000, "grey left out");
        assert_eq!(hot_colour(&icon(&[(768, 0xFFFF_6464), (256, 0xFFFF_0000)])), 0xFF6464, "the fullest group");
        assert_eq!(hot_colour(&icon(&[(512, 0xFFFF_0000), (512, 0xFF00_00FF)])), 0x0000FF, "a tie: the first group");
        assert_eq!(hot_colour(&icon(&[(320, 0xFFFF_0000), (320, 0xFFFF_3C00), (384, 0xFFFF_003C)])), 0xFF1317, "one group's average");
    }

    /// Show desktop over the glass has its three states (measured over black and over white on
    /// Windows 7 at 100%): lighter under the pointer, lighter still pressed.
    #[test]
    fn show_desktop_over_glass_lights_and_presses() {
        let row = |state: i32| (0..SHOW_DESKTOP_W).map(|x| px(AERO_SHOW_PIC, SHOW_DESKTOP_W, x, state * HEIGHT + 20)).collect::<Vec<_>>();
        assert!(row(0) != row(1) && row(1) != row(2));
    }

    /// Brief 116: each slot's frame is the theme's task button in the state Windows 7 uses (1
    /// running, 2 under the pointer, 3 pressed, 4 in front, 5 and 6 in front under the pointer and
    /// pressed, 7 flashing); a pinned program not running has a frame only under the pointer and
    /// pressed. The face under the icon is the theme's own (a white of about 0x15 to 0x20 over the
    /// bar, lighter at the top): over the body a running slot's middle is the body lightened by it.
    /// Measured on the contributor's VM at 100% (a 60-column button): the green fill's columns at 0
    /// to 7% (the picture's side margins ending at column 4), 8% (5 wide), 50% and 99%; the marquee
    /// halfway through its 1500 ms lies over the whole button.
    #[test]
    fn progress_fills_as_measured() {
        let cols = |p: Progress| {
            let mut fb = Framebuffer::new(60, HEIGHT, 0);
            paint_progress(&mut fb, p, 0, 60, HEIGHT);
            (0..60).filter(|&x| fb.get(x, 20) & 0xFF_FFFF != 0).collect::<Vec<_>>()
        };
        let pct = |v: u64| (v * 65534 / 100) as u16;
        assert_eq!(cols(Progress::Normal(0)), [0, 1, 2]);
        assert_eq!(cols(Progress::Normal(pct(7))), [0, 1, 2]);
        assert_eq!(cols(Progress::Normal(pct(8))), [1, 2, 3]);
        assert_eq!(cols(Progress::Normal(pct(50))), (1..29).collect::<Vec<_>>());
        assert_eq!(cols(Progress::Error(pct(99))), (1..58).collect::<Vec<_>>());
        assert!(cols(Progress::Indeterminate(750)).len() > 40);
        assert!(cols(Progress::Indeterminate(0)).is_empty());
    }

    /// Measured on the contributor's VM: the launch feedback is dark at the click, about half lit at
    /// 476 ms and four fifths at 628, whole until 5050 ms, half out at 5575, out at 6100.
    #[test]
    fn launch_feedback_follows_the_measured_timing() {
        assert_eq!((launch_look(0), launch_look(250)), (0, 0));
        assert!((110..=170).contains(&launch_look(476)) && (190..=230).contains(&launch_look(628)));
        assert_eq!((launch_look(890), launch_look(5050)), (255, 255));
        assert!((120..=135).contains(&launch_look(5575)));
        assert_eq!(launch_look(LAUNCH_END_MS), 0);
    }

    /// Measured on the contributor's VM: a flash lights at once and holds, dims to half the orange
    /// and a sixth of the light 3070 ms after, settles to the whole orange without its light; a
    /// redraw puts both out within 600 ms.
    #[test]
    fn flash_follows_the_measured_timing() {
        let at = |on, ms| flash_look(Flash { on, ms });
        assert_eq!(at(true, 0), (0, 0));
        assert_eq!(at(true, 500), (255, 255));
        assert_eq!(at(true, 3070), (125, 43));
        assert_eq!(at(true, 30000), (255, 0));
        assert_eq!(at(false, 0), (255, 255));
        assert_eq!(at(false, 600), (0, 0));
    }

    #[test]
    fn slots_take_the_themes_states() {
        let s = |kind, hot, pressed, flashing: bool| {
            let flash = flashing.then_some(Flash { on: true, ms: 0 });
            Slot { kind, icon: None, windows: 1, hot, pressed, flashing: false, flash, light: None, progress: None, launch: 0 }.frame_state()
        };
        assert_eq!(s(SlotKind::Pinned, false, false, false), None);
        assert_eq!(s(SlotKind::Pinned, true, false, false), Some(9));
        assert_eq!(s(SlotKind::Pinned, true, true, false), Some(10));
        assert_eq!(s(SlotKind::Running, false, false, false), Some(1));
        assert_eq!(s(SlotKind::Running, true, false, false), Some(2));
        assert_eq!(s(SlotKind::Running, true, true, false), Some(3));
        assert_eq!(s(SlotKind::Running, true, true, true), Some(1));
        assert_eq!(s(SlotKind::Front, false, false, false), Some(4));
        assert_eq!(s(SlotKind::Front, true, false, false), Some(5));
        assert_eq!(s(SlotKind::Front, true, true, false), Some(6));
        let font = Font::parse(include_str!("../../tests/fixtures/tahoma-11px.font")).unwrap();
        let bar = SevenBar { slots: vec![Slot::new(SlotKind::Running, None); 3], clock_space: 70, ..SevenBar::default() };
        let l = layout(800, 3, 0, 70);
        let mut fb = Framebuffer::new(800, HEIGHT, 0);
        paint(&mut fb, &bar, &l, &font);
        let r = l.slots[2];
        // The body at row 20 lightened by the face's white there (the theme's 1C1C1C1C, premultiplied).
        let lit = |c: u32| (c * (255 - 0x1C) + 127) / 255 + 0x1C;
        let body = background(&l, 500, 20);
        let want = (lit((body >> 16) & 0xFF) << 16) | (lit((body >> 8) & 0xFF) << 8) | lit(body & 0xFF);
        assert_eq!(fb.get(r.x + 30, 20) & 0xFF_FFFF, want);
        // A stretch keeps the margins and spreads the middle.
        assert_eq!((0..8).map(|x| stretch_index(x, 8, 5, 1, 1)).collect::<Vec<_>>(), [0, 1, 1, 2, 2, 3, 3, 4]);
        assert_eq!(stretch_index(59, 60, 60, 3, 3), 59);
        assert_eq!(stretch_index(51, 52, 60, 3, 3), 59);
    }

    #[test]
    fn the_language_box_takes_windows_7s_rows() {
        // Captured at 96 dpi (26 rows, lower than the margins) and 192 (42: the middle row stretched).
        let rows = |dn| (0..dn).map(|y| grid_index(y, dn, 29, 15, 13)).collect::<Vec<_>>();
        assert_eq!(rows(26), [0, 1, 2, 4, 5, 6, 7, 8, 9, 10, 12, 13, 14, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28]);
        assert_eq!(rows(42)[..17], [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 15]);
        assert_eq!(rows(42)[29..], [16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28]);
        // At 96 dpi the box is 20 x 26, 7 in from the band and 5 down in the 40-row bar.
        let (dpi, font) = (Dpi::P100, Dpi::P100.letters(false));
        assert_eq!(language_box(dpi, font, "FR", Rect::new(100, 0, 35, 40)), Rect::new(107, 5, 20, 26));
    }

    /// Windows 7's language button stands right before the zone, which stays where it was; the
    /// slots and the page arrows end before it; without it, nothing moves.
    #[test]
    fn the_language_button_stands_before_the_zone() {
        for dpi in [Dpi::P100, Dpi::P150, Dpi::P200] {
            let none = layout_with(dpi, 1024, 4, 2, 70, true, 0);
            let with = layout_with(dpi, 1024, 4, 2, 70, true, 30);
            assert_eq!((with.zone, &with.tray_icons), (none.zone, &none.tray_icons));
            assert_eq!((with.language, none.language.w), (Rect::new(none.zone - 30, 0, 30, none.height), 0));
            assert!(with.slots.iter().all(|r| r.right() < with.language.x));
            let paged = layout_paged_with(dpi, 1024, 4, 2, 70, true, 30);
            assert_eq!(paged.pages.map(|p| p.right()), Some(paged.language.x));
        }
    }

    /// Brief 125: with nothing hidden the arrow is not drawn and the icons start 3 columns into the
    /// zone, which moves right by the arrow's button (24 at 100%); with it, as measured (zone 864
    /// on the owner's 1024 bar); the box is centred on the arrow's picture.
    #[test]
    fn the_arrow_shows_only_with_something_hidden() {
        let font = Font::parse(include_str!("../../tests/fixtures/tahoma-11px.font")).unwrap();
        for dpi in [Dpi::P100, Dpi::P150, Dpi::P200] {
            let with = layout_with(dpi, 1024, 0, 2, 70, true, 0);
            let without = layout_with(dpi, 1024, 0, 2, 70, false, 0);
            assert!(with.arrow_shown && !without.arrow_shown);
            assert_eq!(without.zone - with.zone, dpi.tray_x() - NO_ARROW_X);
            assert_eq!(without.tray_icons[0].x, without.zone + NO_ARROW_X);
            assert_eq!(without.tray_icons, with.tray_icons, "the icons stay where they were");
            assert_eq!((without.arrow.w, without.arrow_button.w), (0, 0));
            let bar = SevenBar { tray_icons: vec![], arrow: Press::Hot, clock_space: 70, ..SevenBar::default() };
            let (mut a, mut b) = (Framebuffer::new(1024, with.height, 0), Framebuffer::new(1024, with.height, 0));
            paint(&mut a, &bar, &with, &font);
            paint(&mut b, &bar, &without, &font);
            // Without the arrow its place is the bar's own zone.
            let (x, y) = (with.arrow.x + with.arrow.w / 2, with.arrow.y + with.arrow.h / 2);
            assert_ne!(a.get(x, y), b.get(x, y));
            assert_eq!(b.get(x, y), background(&without, x, y));
        }
        assert_eq!(layout_with(Dpi::P100, 1024, 0, 2, 70, true, 0).zone, 864);
        assert_eq!(overflow_centre(Dpi::P100, 864), 874);
        assert_eq!(overflow_centre(Dpi::P125, 100), 100 + 3 + 12);
        assert_eq!(overflow_centre(Dpi::P150, 100), 100 + 7 + 14);
    }
}
