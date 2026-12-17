//! The look's own mouse pointers for the whole screen while Bevel95 runs (decisions.md, "The look's
//! mouse pointers"): which Windows' pointers a look shows (`Set`), each role's picture enlarged by a
//! whole factor (`picture`), the bytes Windows makes a pointer from (`resource_bytes`, `ani_bytes`),
//! and whether Bevel95 may put them on at all (`decide`: the person's own pointer scheme and
//! Windows' accessibility pointers are respected). The pictures are each Windows' own defaults,
//! cut into `bevel_art` (`art/src/system_pointers.rs`). The Windows side (`platform/win`'s
//! `pointers.rs`) makes the pointers and hands them to Windows; this module has no Windows types.

use crate::art::{self, Look, Pic, Rows};
use crate::theme::{BarStyle, Era};

/// The roles Windows has system pointers for (`SetSystemCursor`'s OCR_ numbers).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Arrow,
    IBeam,
    Wait,
    Cross,
    Up,
    SizeNwse,
    SizeNesw,
    SizeWe,
    SizeNs,
    SizeAll,
    No,
    Hand,
    AppStarting,
    Help,
}

impl Role {
    pub const ALL: [Role; 14] = [
        Role::Arrow,
        Role::IBeam,
        Role::Wait,
        Role::Cross,
        Role::Up,
        Role::SizeNwse,
        Role::SizeNesw,
        Role::SizeWe,
        Role::SizeNs,
        Role::SizeAll,
        Role::No,
        Role::Hand,
        Role::AppStarting,
        Role::Help,
    ];

    /// Windows' number for the role (OCR_NORMAL ... OCR_HELP).
    pub const fn ocr(self) -> u32 {
        match self {
            Role::Arrow => 32512,
            Role::IBeam => 32513,
            Role::Wait => 32514,
            Role::Cross => 32515,
            Role::Up => 32516,
            Role::SizeNwse => 32642,
            Role::SizeNesw => 32643,
            Role::SizeWe => 32644,
            Role::SizeNs => 32645,
            Role::SizeAll => 32646,
            Role::No => 32648,
            Role::Hand => 32649,
            Role::AppStarting => 32650,
            Role::Help => 32651,
        }
    }

    /// Its name in `bevel_art` and in the log.
    pub const fn name(self) -> &'static str {
        match self {
            Role::Arrow => "arrow",
            Role::IBeam => "ibeam",
            Role::Wait => "wait",
            Role::Cross => "cross",
            Role::Up => "up",
            Role::SizeNwse => "size-nwse",
            Role::SizeNesw => "size-nesw",
            Role::SizeWe => "size-we",
            Role::SizeNs => "size-ns",
            Role::SizeAll => "size-all",
            Role::No => "no",
            Role::Hand => "hand",
            Role::AppStarting => "app-starting",
            Role::Help => "help",
        }
    }
}

/// Whose pointers: one of the five Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Set {
    Win95,
    Win98,
    Win2000,
    WinXp,
    Win7,
    /// Windows 3.1's (2026-12-10): VGA.DRV's ten; where it had none (no, hand, the arrow with the
    /// hourglass, the arrow with the question mark) its arrow.
    Win31,
}

impl Set {
    pub const ALL: [Set; 6] = [Set::Win95, Set::Win98, Set::Win2000, Set::WinXp, Set::Win7, Set::Win31];

    pub const fn title(self) -> &'static str {
        match self {
            Set::Win95 => "Windows 95",
            Set::Win98 => "Windows 98",
            Set::Win2000 => "Windows 2000",
            Set::WinXp => "Windows XP",
            Set::Win7 => "Windows 7",
            Set::Win31 => "Windows 3.1",
        }
    }

    const fn look(self) -> Look {
        match self {
            Set::Win95 => Look::Win95,
            Set::Win98 => Look::Win98,
            Set::Win2000 => Look::Win2000,
            Set::WinXp => Look::WinXp,
            Set::Win7 => Look::Win7,
            Set::Win31 => Look::Win31,
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

/// The pointers of the look as the person picked it: XP's and 7's under their bar styles, else
/// the classic look's own.
pub const fn set_for(era: Era, style: BarStyle) -> Set {
    match (style, era) {
        (BarStyle::Xp, _) => Set::WinXp,
        // Vista (2026-12-09): 7's set, borrowed (Vista's own pointers not cut from its PC yet).
        (BarStyle::Seven | BarStyle::Vista, _) => Set::Win7,
        (BarStyle::Win31, _) => Set::Win31,
        (BarStyle::Classic, Era::Win95) => Set::Win95,
        (BarStyle::Classic, Era::Win98) => Set::Win98,
        (BarStyle::Classic, Era::Win2000) => Set::Win2000,
    }
}

/// The whole factor a pointer is enlarged by at the size `quarters`/4: the size rounded to the
/// nearest whole number (halfway: the larger), at least 1. Every pixel becomes a block.
pub const fn factor(quarters: i32) -> i32 {
    let f = (quarters + 2) / 4;
    if f < 1 { 1 } else { f }
}

/// A hot spot at `factor`: the middle of its enlarged block (as the kit's drawn pointers,
/// `winkit::pointer`).
pub const fn hot_at(hot: (i32, i32), factor: i32) -> (i32, i32) {
    (hot.0 * factor + factor / 2, hot.1 * factor + factor / 2)
}

/// One pixel of a pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Px {
    Clear,
    /// The screen under it inverted.
    Invert,
    /// A color, 0xAARRGGBB with straight alpha (0xFF000000 black, 0xFFFFFFFF white).
    Argb(u32),
}

/// A pointer as Windows is to show it: its frames (one for a still picture), each `w` x `h`, its
/// hot spot, and for an animation its steps (frame, time in 1/60 s).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub w: i32,
    pub h: i32,
    pub hot: (i32, i32),
    pub frames: Vec<Vec<Px>>,
    pub steps: Vec<(usize, u32)>,
}

impl Picture {
    pub fn px(&self, frame: usize, x: i32, y: i32) -> Px {
        self.frames[frame][(y * self.w + x) as usize]
    }

    /// Black, white, see-through and inverted only (Windows' one-bit pointers).
    pub fn is_one_bit(&self) -> bool {
        self.frames
            .iter()
            .flatten()
            .all(|p| matches!(p, Px::Clear | Px::Invert | Px::Argb(0xFF00_0000) | Px::Argb(0xFFFF_FFFF)))
    }

    pub fn is_animated(&self) -> bool {
        !self.steps.is_empty()
    }

    /// Each pixel a `factor` x `factor` block, the hot spot in the middle of its block.
    pub fn enlarged(&self, factor: i32) -> Picture {
        let k = factor.max(1);
        if k == 1 {
            return self.clone();
        }
        let (w, h) = (self.w * k, self.h * k);
        let frames = (0..self.frames.len())
            .map(|f| (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| self.px(f, x / k, y / k)).collect())
            .collect();
        Picture { w, h, hot: hot_at(self.hot, k), frames, steps: self.steps.clone() }
    }
}

/// Where a role's picture is kept: rows of one bit (95 to XP, 7's I-beam and cross), or 7's
/// R G B A frames in the shared art file. `hot`: 0xWWHH_XXYY (art/src/system_pointers.rs).
#[derive(Clone, Copy)]
enum Source {
    Rows { rows: &'static Rows, hot: u32 },
    Rgba { pic: Pic, hot: u32, steps: &'static [u32] },
}

/// Windows 7's roles that are its Aero scheme's files (the others are its user32.dll's rows).
const fn is_aero(role: Role) -> bool {
    !matches!(role, Role::IBeam | Role::Cross)
}

const fn hot_name(role: Role, aero: bool) -> &'static str {
    // Spelled out: the lookups run while the core is built, where strings cannot be joined.
    macro_rules! names {
        ($($r:ident => $n:literal),* $(,)?) => {
            match role { $(Role::$r => if aero { concat!("seven/pointer/", $n, "/hot") } else { concat!("pointer/", $n, "/hot") }),* }
        };
    }
    names!(Arrow => "arrow", IBeam => "ibeam", Wait => "wait", Cross => "cross", Up => "up", SizeNwse => "size-nwse",
        SizeNesw => "size-nesw", SizeWe => "size-we", SizeNs => "size-ns", SizeAll => "size-all", No => "no", Hand => "hand",
        AppStarting => "app-starting", Help => "help")
}

const fn pic_name(role: Role, aero: bool) -> &'static str {
    macro_rules! names {
        ($($r:ident => $n:literal),* $(,)?) => {
            match role { $(Role::$r => if aero { concat!("seven/pointer/", $n) } else { concat!("pointer/", $n) }),* }
        };
    }
    names!(Arrow => "arrow", IBeam => "ibeam", Wait => "wait", Cross => "cross", Up => "up", SizeNwse => "size-nwse",
        SizeNesw => "size-nesw", SizeWe => "size-we", SizeNs => "size-ns", SizeAll => "size-all", No => "no", Hand => "hand",
        AppStarting => "app-starting", Help => "help")
}

/// The role's picture in `set`. Windows 95 had no hand: it showed its arrow there (each look stays
/// pure: never another Windows' hand).
/// The packed hot spot of `role`'s picture; 0 when there is no art in this
/// build (without `generic-art` no pointer is ever drawn, lot 8).
const fn hot(role: Role, aero: bool, look: Look) -> u32 {
    let colors = art::colors(hot_name(role, aero), look);
    if colors.is_empty() { 0 } else { colors[0] }
}

const fn source(set: Set, role: Role) -> Source {
    let role = if matches!(set, Set::Win95) && matches!(role, Role::Hand) { Role::Arrow } else { role };
    // Windows 3.1 had none of these four: its arrow.
    let role = if matches!(set, Set::Win31) && matches!(role, Role::No | Role::Hand | Role::AppStarting | Role::Help) {
        Role::Arrow
    } else {
        role
    };
    let look = set.look();
    if matches!(set, Set::Win7) && is_aero(role) {
        let steps: &'static [u32] = match role {
            Role::Wait => art::colors("seven/pointer/wait/steps", Look::Win7),
            Role::AppStarting => art::colors("seven/pointer/app-starting/steps", Look::Win7),
            _ => &[],
        };
        return Source::Rgba {
            pic: art::pic(pic_name(role, true), look),
            hot: hot(role, true, look),
            steps,
        };
    }
    Source::Rows { rows: art::rows(pic_name(role, false), look), hot: hot(role, false, look) }
}

/// Every set's every role, looked up while the core is built.
static SOURCES: [[Source; 14]; 6] = {
    let placeholder = Source::Rows { rows: art::rows("pointer/arrow", Look::Win95), hot: 0 };
    let mut out = [[placeholder; 14]; 6];
    let mut s = 0;
    while s < 6 {
        let mut r = 0;
        while r < 14 {
            out[s][r] = source(Set::ALL[s], Role::ALL[r]);
            r += 1;
        }
        s += 1;
    }
    out
};

/// The size and hot spot packed as 0xWWHH_XXYY.
const fn unpack(hot: u32) -> (i32, i32, (i32, i32)) {
    ((hot >> 24) as i32, ((hot >> 16) & 0xFF) as i32, (((hot >> 8) & 0xFF) as i32, (hot & 0xFF) as i32))
}

fn row_px(rows: &Rows, x: i32, y: i32) -> Px {
    let ch = rows.rows[y as usize].as_bytes()[x as usize];
    match ch {
        b'#' => Px::Argb(0xFF00_0000),
        b'o' => Px::Argb(0xFFFF_FFFF),
        b'~' => Px::Invert,
        b'.' => Px::Clear,
        c => match rows.palette.iter().find(|(k, _)| *k == c) {
            Some((_, rgb)) => Px::Argb(0xFF00_0000 | rgb),
            None => Px::Clear,
        },
    }
}

/// The role's picture in `set` at 1x, as cut (needs the art file for Windows 7's).
pub fn original(set: Set, role: Role) -> Picture {
    let r = Role::ALL.iter().position(|&x| x == role).unwrap_or(0);
    match SOURCES[set.index()][r] {
        Source::Rows { rows, hot } => {
            let (_, _, hot) = unpack(hot);
            let frame =
                (0..rows.h).flat_map(|y| (0..rows.w).map(move |x| (x, y))).map(|(x, y)| row_px(rows, x, y)).collect();
            Picture { w: rows.w, h: rows.h, hot, frames: vec![frame], steps: Vec::new() }
        }
        Source::Rgba { pic, hot, steps } => {
            let (w, h, hot) = unpack(hot);
            let bytes = pic.bytes();
            let size = (w * h * 4) as usize;
            let frames =
                bytes
                    .chunks_exact(size)
                    .map(|f| {
                        f.as_chunks::<4>()
                            .0
                            .iter()
                            .map(|c| {
                                if c[3] == 0 {
                                    Px::Clear
                                } else {
                                    Px::Argb(u32::from_be_bytes([c[3], c[0], c[1], c[2]]))
                                }
                            })
                            .collect()
                    })
                    .collect();
            let steps = steps.iter().map(|s| ((s >> 16) as usize, s & 0xFFFF)).collect();
            Picture { w, h, hot, frames, steps }
        }
    }
}

/// The role's picture in `set` enlarged by `factor` (Windows 7's 48-pixel pictures are never used:
/// 1.5 is not a whole factor; at every factor its 32-pixel one is enlarged).
pub fn picture(set: Set, role: Role, factor: i32) -> Picture {
    original(set, role).enlarged(factor)
}

/// The side of the square a pointer is made in: a multiple of 32 holding the picture.
pub fn canvas(p: &Picture) -> i32 {
    ((p.w.max(p.h) + 31) / 32 * 32).max(32)
}

fn push16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn push32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// One frame as a device-independent bitmap of a cursor (BITMAPINFOHEADER of the doubled height,
/// palette, the color bits, the AND mask, both bottom-up), in the `canvas` square: one bit for a
/// black-and-white pointer (inverted pixels kept as Windows draws them), else 32 bits with alpha.
pub fn dib_bytes(p: &Picture, frame: usize) -> Vec<u8> {
    let side = canvas(p);
    let one_bit = p.is_one_bit();
    let bpp: u16 = if one_bit { 1 } else { 32 };
    let xor_stride = ((side * bpp as i32 + 31) / 32 * 4) as usize;
    let and_stride = ((side + 31) / 32 * 4) as usize;
    let mut out = Vec::new();
    push32(&mut out, 40);
    push32(&mut out, side as u32);
    push32(&mut out, (side * 2) as u32);
    push16(&mut out, 1);
    push16(&mut out, bpp);
    push32(&mut out, 0);
    push32(&mut out, ((xor_stride + and_stride) * side as usize) as u32);
    push32(&mut out, 0);
    push32(&mut out, 0);
    push32(&mut out, if one_bit { 2 } else { 0 });
    push32(&mut out, 0);
    if one_bit {
        out.extend_from_slice(&[0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0]);
    }
    let at = |x: i32, y: i32| if x < p.w && y < p.h { p.px(frame, x, y) } else { Px::Clear };
    let mut xor = vec![0u8; xor_stride * side as usize];
    let mut and = vec![0u8; and_stride * side as usize];
    for y in 0..side {
        let row = (side - 1 - y) as usize;
        for x in 0..side {
            let px = at(x, y);
            let (mask, white, argb) = match px {
                Px::Clear => (true, false, 0),
                Px::Invert => (true, true, 0),
                Px::Argb(c) if one_bit => (false, c == 0xFFFF_FFFF, c),
                Px::Argb(c) => (c >> 24 == 0, false, c),
            };
            if mask {
                and[row * and_stride + (x / 8) as usize] |= 0x80 >> (x % 8);
            }
            if one_bit {
                if white {
                    xor[row * xor_stride + (x / 8) as usize] |= 0x80 >> (x % 8);
                }
            } else {
                assert!(px != Px::Invert, "an inverted pixel in a pointer with alpha");
                let o = row * xor_stride + x as usize * 4;
                xor[o..o + 4].copy_from_slice(&[argb as u8, (argb >> 8) as u8, (argb >> 16) as u8, (argb >> 24) as u8]);
            }
        }
    }
    out.extend_from_slice(&xor);
    out.extend_from_slice(&and);
    out
}

/// A cursor resource for one frame (the hot spot, then `dib_bytes`): what Windows'
/// CreateIconFromResourceEx makes a pointer of.
pub fn resource_bytes(p: &Picture, frame: usize) -> Vec<u8> {
    let mut out = Vec::new();
    push16(&mut out, p.hot.0 as u16);
    push16(&mut out, p.hot.1 as u16);
    out.extend_from_slice(&dib_bytes(p, frame));
    out
}

/// One frame as a cursor file (.cur): the directory of one picture, then `dib_bytes`.
fn cur_file(p: &Picture, frame: usize) -> Vec<u8> {
    let dib = dib_bytes(p, frame);
    let side = canvas(p);
    let side_byte = if side >= 256 { 0 } else { side as u8 };
    let mut out = Vec::new();
    push16(&mut out, 0);
    push16(&mut out, 2);
    push16(&mut out, 1);
    out.extend_from_slice(&[side_byte, side_byte, 0, 0]);
    push16(&mut out, p.hot.0 as u16);
    push16(&mut out, p.hot.1 as u16);
    push32(&mut out, dib.len() as u32);
    push32(&mut out, 22);
    out.extend_from_slice(&dib);
    out
}

fn chunk(out: &mut Vec<u8>, id: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(id);
    push32(out, body.len() as u32);
    out.extend_from_slice(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
}

/// An animated pointer as Windows' .ani format (RIFF "ACON": the header, each step's time and frame,
/// the frames as cursor files), which CreateIconFromResourceEx also takes.
pub fn ani_bytes(p: &Picture) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(b"ACON");
    let mut anih = Vec::new();
    for v in [36, p.frames.len() as u32, p.steps.len() as u32, 0, 0, 0, 0, p.steps.first().map_or(1, |s| s.1), 3] {
        push32(&mut anih, v);
    }
    chunk(&mut body, b"anih", &anih);
    let mut rate = Vec::new();
    let mut seq = Vec::new();
    for (frame, jiffies) in &p.steps {
        push32(&mut rate, *jiffies);
        push32(&mut seq, *frame as u32);
    }
    chunk(&mut body, b"rate", &rate);
    chunk(&mut body, b"seq ", &seq);
    let mut list = Vec::new();
    list.extend_from_slice(b"fram");
    for f in 0..p.frames.len() {
        chunk(&mut list, b"icon", &cur_file(p, f));
    }
    chunk(&mut body, b"LIST", &list);
    let mut out = Vec::new();
    chunk(&mut out, b"RIFF", &body);
    out
}

/// What settings.txt says (`pointers`): nothing (`None`), yes or no.
pub type Setting = Option<bool>;

/// What Windows' own pointer settings are now (read, never written, by the Windows side).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// Windows' pointers are larger than standard or not white (its accessibility settings).
    pub accessibility: bool,
    /// A pointer scheme of the person's own (anything but Windows' standard pointers).
    pub own_scheme: bool,
}

/// Whether the look's pointers go on, and if not, why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    On,
    /// Windows' larger or colored pointers: never touched, whatever the setting says.
    Accessibility,
    /// The person's own scheme, with the setting at its default: left alone.
    OwnScheme,
    /// The setting says no.
    Off,
}

impl Decision {
    pub fn is_on(self) -> bool {
        self == Decision::On
    }

    /// The word for the log.
    pub fn word(self) -> &'static str {
        match self {
            Decision::On => "on",
            Decision::Accessibility => "left alone (accessibility pointers)",
            Decision::OwnScheme => "left alone (a scheme of the person's own)",
            Decision::Off => "off",
        }
    }
}

/// The rule: accessibility pointers are never touched; the person's own scheme only when they
/// ticked the box themselves (`Some(true)`); otherwise on unless switched off.
pub fn decide(setting: Setting, facts: Facts) -> Decision {
    if facts.accessibility {
        return Decision::Accessibility;
    }
    match setting {
        Some(false) => Decision::Off,
        Some(true) => Decision::On,
        None if facts.own_scheme => Decision::OwnScheme,
        None => Decision::On,
    }
}

/// Whether Windows' accessibility pointer settings are in use: `cursor_size` (HKCU\Software\
/// Microsoft\Accessibility CursorSize: 1 standard, up to 15), `cursor_type` (its CursorType: 0 white,
/// the standard; 1 black, 2 inverted, 6 a color) and `base_size` (HKCU\Control Panel\Cursors
/// CursorBaseSize: 32 standard). A value that is not there is the standard.
pub fn accessibility(cursor_size: Option<u32>, cursor_type: Option<u32>, base_size: Option<u32>) -> bool {
    cursor_size.is_some_and(|s| s > 1) || cursor_type.is_some_and(|t| t != 0) || base_size.is_some_and(|b| b != 32)
}

/// The standard pointers' files of today's Windows (its "Windows Default" scheme), by the role's
/// value name under HKCU\Control Panel\Cursors; "" where the standard is no file (user32's own).
const STANDARD_FILES: [(&str, &str); 17] = [
    ("Arrow", "aero_arrow.cur"),
    ("Help", "aero_helpsel.cur"),
    ("AppStarting", "aero_working.ani"),
    ("Wait", "aero_busy.ani"),
    ("Crosshair", ""),
    ("IBeam", ""),
    ("NWPen", "aero_pen.cur"),
    ("No", "aero_unavail.cur"),
    ("SizeNS", "aero_ns.cur"),
    ("SizeWE", "aero_ew.cur"),
    ("SizeNWSE", "aero_nwse.cur"),
    ("SizeNESW", "aero_nesw.cur"),
    ("SizeAll", "aero_move.cur"),
    ("UpArrow", "aero_up.cur"),
    ("Hand", "aero_link.cur"),
    ("Pin", "aero_pin.cur"),
    ("Person", "aero_person.cur"),
];

/// What the person's pointer scheme is (the values under HKCU\Control Panel\Cursors).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    /// Windows' standard pointers (every role its standard file, or empty: user32's own).
    Standard,
    /// One of Windows' own accessibility pointer sets chosen in the old Mouse Properties (its large,
    /// extra large, black, inverted or magnified schemes), or the per-user files Windows 11 writes
    /// for a coloured or sized pointer: never touched, whatever the setting says.
    Accessibility,
    /// A scheme of the person's own (any other file).
    Own,
}

/// A path as stored, lower case, with `%SystemRoot%` or `%windir%` at its start written out as
/// Windows' folder (`windows_dir`): an expanded and an unexpanded path compare alike.
pub fn normal_path(value: &str, windows_dir: &str) -> String {
    let v = value.trim().to_ascii_lowercase();
    let dir = windows_dir.trim_end_matches('\\').to_ascii_lowercase();
    for var in ["%systemroot%", "%windir%"] {
        if let Some(rest) = v.strip_prefix(var) {
            return format!("{dir}{rest}");
        }
    }
    v
}

/// The file names (lower case) in Windows' own Cursors folder that Windows' registered pointer
/// schemes name, other than the standard ones: `schemes` are the values under HKLM\SOFTWARE\
/// Microsoft\Windows\CurrentVersion\Control Panel\Cursors\Schemes as stored (each a list of paths
/// separated by commas; read, never written). On Windows 10 and 11 every such scheme is an
/// accessibility one (read on this PC 2026-12-08: Magnified, Windows Aero L and XL, Windows Black,
/// Inverted and Standard each in large and extra large; "Windows Aero" is the standard).
pub fn windows_scheme_files(schemes: &[String], windows_dir: &str) -> Vec<String> {
    let folder = format!("{}\\cursors\\", windows_dir.trim_end_matches('\\').to_ascii_lowercase());
    let mut out: Vec<String> = Vec::new();
    for scheme in schemes {
        for part in scheme.split(',') {
            let p = normal_path(part, windows_dir);
            let Some(name) = p.strip_prefix(&folder) else { continue };
            if name.is_empty() || name.contains('\\') || STANDARD_FILES.iter().any(|(_, f)| *f == name) {
                continue;
            }
            if !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// Windows' accessibility pointer files by their names as Windows 10 and 11 name them (read on this
/// PC's registry 2026-12-08; the fallback when the registered schemes cannot be read): the stems'
/// endings of the large, extra large, black and inverted sets, and the magnified set's own names.
fn named_like_accessibility(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else { return false };
    if ext != "cur" && ext != "ani" {
        return false;
    }
    const ENDINGS: [&str; 9] = ["_l", "_xl", "_m", "_r", "_rl", "_rm", "_i", "_il", "_im"];
    const MAGNIFIED: [&str; 13] =
        ["larrow", "lappstrt", "lwait", "lcross", "libeam", "lnodrop", "lns", "lwe", "lnwse", "lnesw", "lmove", "lpin", "lperson"];
    ENDINGS.iter().any(|e| stem.ends_with(e)) || MAGNIFIED.contains(&stem)
}

/// What the values under HKCU\Control Panel\Cursors (`values`: name, text as stored) are: roles only
/// (the scheme's name, Scheme Source, CursorBaseSize, ... do not count). A role whose file is one of
/// Windows' accessibility sets (in `windows_files`, from `windows_scheme_files`, or named as those
/// are) or a per-user generated pointer makes it `Accessibility`, which wins; any other file, a
/// scheme of the person's own; else Windows' standard. `windows_dir`: e.g. "C:\Windows".
pub fn scheme(values: &[(String, String)], windows_dir: &str, windows_files: &[String]) -> Scheme {
    let folder = format!("{}\\cursors\\", windows_dir.trim_end_matches('\\').to_ascii_lowercase());
    let mut own = false;
    for (name, value) in values {
        let Some((_, standard)) = STANDARD_FILES.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) else {
            continue;
        };
        let v = normal_path(value, windows_dir);
        if v.is_empty() {
            continue;
        }
        // Windows 11's own coloured or sized pointers: files it writes for the person.
        if v.contains("\\appdata\\local\\microsoft\\windows\\cursors\\") || v.starts_with("%localappdata%\\microsoft\\windows\\cursors\\") {
            return Scheme::Accessibility;
        }
        if let Some(file) = v.strip_prefix(&folder) {
            if windows_files.iter().any(|f| f == file) || named_like_accessibility(file) {
                return Scheme::Accessibility;
            }
            if !standard.is_empty() && file == *standard {
                continue;
            }
        }
        own = true;
    }
    if own { Scheme::Own } else { Scheme::Standard }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn each_look_has_its_own_windows_pointers() {
        assert_eq!(set_for(Era::Win95, BarStyle::Classic), Set::Win95);
        assert_eq!(set_for(Era::Win98, BarStyle::Classic), Set::Win98);
        assert_eq!(set_for(Era::Win2000, BarStyle::Classic), Set::Win2000);
        assert_eq!(set_for(Era::Win2000, BarStyle::Xp), Set::WinXp);
        assert_eq!(set_for(Era::Win2000, BarStyle::Seven), Set::Win7);
    }

    #[test]
    fn the_factor_is_the_size_rounded_to_a_whole_number() {
        assert_eq!([4, 5, 6, 7, 8, 9, 10, 12, 16].map(factor), [1, 1, 2, 2, 2, 2, 3, 3, 4]);
        assert_eq!(factor(0), 1);
        assert_eq!(factor(2), 1);
    }

    #[test]
    fn the_hot_spot_is_the_middle_of_its_block() {
        assert_eq!(hot_at((0, 0), 1), (0, 0));
        assert_eq!(hot_at((0, 0), 2), (1, 1));
        assert_eq!(hot_at((9, 9), 2), (19, 19));
        assert_eq!(hot_at((3, 8), 3), (10, 25));
        let p = picture(Set::Win95, Role::IBeam, 1);
        let q = picture(Set::Win95, Role::IBeam, 3);
        assert_eq!((q.w, q.h, q.hot), (p.w * 3, p.h * 3, hot_at(p.hot, 3)));
        assert_eq!(q.px(0, q.hot.0, q.hot.1), p.px(0, p.hot.0, p.hot.1));
    }

    #[test]
    fn every_role_of_every_set_is_there() {
        for set in Set::ALL {
            for role in Role::ALL {
                let p = original(set, role);
                assert!(p.w > 0 && p.h > 0 && p.w <= 32 && p.h <= 32, "{set:?} {role:?}");
                assert!(p.hot.0 < p.w && p.hot.1 < p.h, "{set:?} {role:?} hot spot inside");
                assert!(p.frames.iter().all(|f| f.len() == (p.w * p.h) as usize));
                assert_eq!(
                    p.is_one_bit(),
                    set != Set::Win7 || matches!(role, Role::IBeam | Role::Cross),
                    "{set:?} {role:?}"
                );
                assert_eq!(p.is_animated(), set == Set::Win7 && matches!(role, Role::Wait | Role::AppStarting));
            }
        }
        // 95 had no hand: its arrow.
        assert_eq!(original(Set::Win95, Role::Hand), original(Set::Win95, Role::Arrow));
        assert_ne!(original(Set::Win98, Role::Hand), original(Set::Win98, Role::Arrow));
        // 3.1 had no hand, "no", busy arrow or help arrow: its arrow; its four-headed arrow is its own.
        for role in [Role::Hand, Role::No, Role::AppStarting, Role::Help] {
            assert_eq!(original(Set::Win31, role), original(Set::Win31, Role::Arrow));
        }
        assert_ne!(original(Set::Win31, Role::SizeAll), original(Set::Win31, Role::Arrow));
        assert_ne!(original(Set::Win31, Role::Arrow), original(Set::Win95, Role::Arrow));
        // The animations: 18 frames, 3/60 and 2/60 s a step.
        let busy = original(Set::Win7, Role::Wait);
        assert_eq!((busy.frames.len(), busy.steps.len(), busy.steps[0].1), (18, 18, 3));
        assert_eq!(original(Set::Win7, Role::AppStarting).steps[5], (5, 2));
    }

    #[test]
    fn the_arrow_tips_are_their_hot_spots() {
        for set in Set::ALL {
            let p = original(set, Role::Arrow);
            let tip = p.px(0, p.hot.0, p.hot.1);
            match set {
                // Aero's arrow is smoothed: its tip a nearly opaque dark pixel.
                Set::Win7 => {
                    assert!(matches!(tip, Px::Argb(c) if c >> 24 > 0xC0 && c & 0xFF_FFFF < 0x40_4040), "{tip:?}")
                }
                _ => assert_eq!(tip, Px::Argb(0xFF00_0000), "{set:?}"),
            }
        }
    }

    #[test]
    fn the_decision_respects_the_person() {
        let plain = Facts::default();
        let own = Facts { own_scheme: true, accessibility: false };
        let access = Facts { own_scheme: false, accessibility: true };
        assert_eq!(decide(None, plain), Decision::On);
        assert_eq!(decide(Some(true), plain), Decision::On);
        assert_eq!(decide(Some(false), plain), Decision::Off);
        assert_eq!(decide(None, own), Decision::OwnScheme);
        assert_eq!(decide(Some(true), own), Decision::On, "ticked by the person: theirs to choose");
        assert_eq!(decide(Some(false), own), Decision::Off);
        for setting in [None, Some(true), Some(false)] {
            assert_eq!(decide(setting, access), Decision::Accessibility);
            assert_eq!(decide(setting, Facts { own_scheme: true, accessibility: true }), Decision::Accessibility);
        }
    }

    #[test]
    fn accessibility_is_size_or_color() {
        assert!(!accessibility(None, None, None));
        assert!(!accessibility(Some(1), Some(0), Some(32)));
        assert!(accessibility(Some(2), None, None));
        assert!(accessibility(None, Some(1), None));
        assert!(accessibility(None, Some(6), None));
        assert!(accessibility(None, None, Some(48)));
    }

    #[test]
    fn only_a_scheme_other_than_windows_standard_is_the_persons_own() {
        let win = "C:\\Windows";
        // Windows 11's own standard, as this PC had it (read 2026-12-08).
        let standard = s(&[
            ("", "Windows Default"),
            ("Scheme Source", "2"),
            ("CursorBaseSize", "32"),
            ("AppStarting", "C:\\Windows\\cursors\\aero_working.ani"),
            ("Arrow", "C:\\Windows\\cursors\\aero_arrow.cur"),
            ("Crosshair", ""),
            ("Hand", "C:\\Windows\\cursors\\aero_link.cur"),
            ("Help", "C:\\Windows\\cursors\\aero_helpsel.cur"),
            ("IBeam", ""),
            ("No", "C:\\Windows\\cursors\\aero_unavail.cur"),
            ("NWPen", "C:\\Windows\\cursors\\aero_pen.cur"),
            ("SizeAll", "C:\\Windows\\cursors\\aero_move.cur"),
            ("SizeNESW", "C:\\Windows\\cursors\\aero_nesw.cur"),
            ("SizeNS", "C:\\Windows\\cursors\\aero_ns.cur"),
            ("SizeNWSE", "C:\\Windows\\cursors\\aero_nwse.cur"),
            ("SizeWE", "C:\\Windows\\cursors\\aero_ew.cur"),
            ("UpArrow", "C:\\Windows\\cursors\\aero_up.cur"),
            ("Wait", "C:\\Windows\\cursors\\aero_busy.ani"),
        ]);
        let none: &[String] = &[];
        assert_eq!(scheme(&standard, win, none), Scheme::Standard);
        assert_eq!(scheme(&[], win, none), Scheme::Standard, "no values: user32's own");
        // %SystemRoot%, %windir% and the expanded path compare alike.
        assert_eq!(scheme(&s(&[("Arrow", "%SystemRoot%\\cursors\\aero_arrow.cur"), ("IBeam", "")]), win, none), Scheme::Standard);
        assert_eq!(scheme(&s(&[("Arrow", "%windir%\\Cursors\\aero_arrow.cur")]), win, none), Scheme::Standard);
        assert_eq!(scheme(&s(&[("arrow", "c:\\windows\\Cursors\\AERO_ARROW.CUR")]), "C:\\Windows\\", none), Scheme::Standard);
        // A downloaded set, an I-beam of one's own: the person's.
        assert_eq!(scheme(&s(&[("Arrow", "D:\\Pointers\\aero_arrow.cur")]), win, none), Scheme::Own);
        assert_eq!(scheme(&s(&[("IBeam", "C:\\Windows\\cursors\\my_beam.cur")]), win, none), Scheme::Own);
        assert_eq!(scheme(&s(&[("Crosshair", "%windir%\\cursors\\cross.cur")]), win, none), Scheme::Own);
        // Windows' own accessibility sets, by the names this Windows gives them (read from the
        // registered schemes, and by their pattern when those cannot be read).
        for file in ["aero_arrow_l.cur", "aero_busy_xl.ani", "arrow_rl.cur", "beam_r.cur", "arrow_im.cur", "help_m.cur", "larrow.cur", "lnodrop.cur"] {
            for dir in ["C:\\Windows\\cursors\\", "%SystemRoot%\\cursors\\", "%windir%\\Cursors\\"] {
                let v = s(&[("Arrow", "C:\\Windows\\cursors\\aero_arrow.cur"), ("IBeam", &format!("{dir}{file}"))]);
                assert_eq!(scheme(&v, win, none), Scheme::Accessibility, "{dir}{file}");
            }
        }
        // Accessibility wins over a file of one's own beside it.
        let mixed = s(&[("Arrow", "D:\\Pointers\\a.cur"), ("Hand", "%SystemRoot%\\cursors\\aero_link_i.cur")]);
        assert_eq!(scheme(&mixed, win, none), Scheme::Accessibility);
        // Windows 11's generated coloured or sized pointers.
        assert_eq!(
            scheme(&s(&[("Hand", "C:\\Users\\x\\AppData\\Local\\Microsoft\\Windows\\Cursors\\hand_eoa.cur")]), win, none),
            Scheme::Accessibility
        );
        assert_eq!(scheme(&s(&[("Arrow", "%LOCALAPPDATA%\\Microsoft\\Windows\\Cursors\\arrow_eoa.cur")]), win, none), Scheme::Accessibility);
        // A registered scheme's file of a name the pattern does not know counts by the registry.
        let registered = windows_scheme_files(&["%SystemRoot%\\cursors\\odd.cur,,%SystemRoot%\\cursors\\aero_arrow.cur,@main.cpl,-1".to_string()], win);
        assert_eq!(registered, vec!["odd.cur".to_string()], "the standard files are not among them");
        assert_eq!(scheme(&s(&[("Arrow", "C:\\Windows\\cursors\\odd.cur")]), win, &registered), Scheme::Accessibility);
        assert_eq!(scheme(&s(&[("Arrow", "C:\\Windows\\cursors\\odd.cur")]), win, none), Scheme::Own);
    }

    /// This PC's registered schemes (read 2026-12-08, HKLM ... Control Panel\Cursors\Schemes, two of
    /// them abridged): every file but the standard ones is an accessibility one, and the pattern
    /// knows each of them too.
    #[test]
    fn this_pcs_registered_schemes_are_accessibility_sets() {
        let win = "C:\\Windows";
        let schemes = [
            "%SystemRoot%\\cursors\\larrow.cur,,%SystemRoot%\\cursors\\lappstrt.cur,%SystemRoot%\\cursors\\lwait.cur,%SystemRoot%\\cursors\\lcross.cur,%SystemRoot%\\cursors\\libeam.cur,,%SystemRoot%\\cursors\\lnodrop.cur,%SystemRoot%\\cursors\\lns.cur,%SystemRoot%\\cursors\\lwe.cur,%SystemRoot%\\cursors\\lnwse.cur,%SystemRoot%\\cursors\\lnesw.cur,%SystemRoot%\\cursors\\lmove.cur,,,%SystemRoot%\\cursors\\lpin.cur,%SystemRoot%\\cursors\\lperson.cur,@%systemroot%\\system32\\main.cpl,-1007",
            "%SystemRoot%\\cursors\\aero_arrow.cur,%SystemRoot%\\cursors\\aero_helpsel.cur,%SystemRoot%\\cursors\\aero_working.ani,%SystemRoot%\\cursors\\aero_busy.ani,,,%SystemRoot%\\cursors\\aero_pen.cur,%SystemRoot%\\cursors\\aero_unavail.cur,%SystemRoot%\\cursors\\aero_ns.cur,%SystemRoot%\\cursors\\aero_ew.cur,%SystemRoot%\\cursors\\aero_nwse.cur,%SystemRoot%\\cursors\\aero_nesw.cur,%SystemRoot%\\cursors\\aero_move.cur,%SystemRoot%\\cursors\\aero_up.cur,%SystemRoot%\\cursors\\aero_link.cur,%SystemRoot%\\cursors\\aero_pin.cur,%SystemRoot%\\cursors\\aero_person.cur,@%systemroot%\\system32\\main.cpl,-1020",
            "%SystemRoot%\\cursors\\aero_arrow_xl.cur,%SystemRoot%\\cursors\\aero_helpsel_xl.cur,%SystemRoot%\\cursors\\aero_working_xl.ani,%SystemRoot%\\cursors\\aero_busy_xl.ani",
            "%SystemRoot%\\cursors\\arrow_r.cur,%SystemRoot%\\cursors\\help_r.cur,%SystemRoot%\\cursors\\wait_r.cur,%SystemRoot%\\cursors\\busy_r.cur,%SystemRoot%\\cursors\\cross_r.cur,%SystemRoot%\\cursors\\beam_r.cur,%SystemRoot%\\cursors\\size4_r.cur",
            "%SystemRoot%\\cursors\\arrow_il.cur,%SystemRoot%\\cursors\\aero_link_il.cur,%SystemRoot%\\cursors\\person_im.cur,%SystemRoot%\\cursors\\up_l.cur,%SystemRoot%\\cursors\\size1_m.cur,%SystemRoot%\\cursors\\no_rm.cur",
        ]
        .map(String::from);
        let files = windows_scheme_files(&schemes, win);
        assert!(!files.is_empty() && !files.iter().any(|f| f.starts_with("aero_") && !f.contains("_xl") && !f.contains("_i")));
        for f in &files {
            assert!(named_like_accessibility(f), "{f}");
        }
        for (_, standard) in STANDARD_FILES {
            assert!(standard.is_empty() || !named_like_accessibility(standard), "{standard}");
        }
    }

    #[test]
    fn a_one_bit_pointer_keeps_its_inverted_pixels() {
        let p = picture(Set::Win95, Role::IBeam, 1);
        assert!(p.frames[0].contains(&Px::Invert));
        let d = resource_bytes(&p, 0);
        assert_eq!((u16::from_le_bytes([d[0], d[1]]) as i32, u16::from_le_bytes([d[2], d[3]]) as i32), p.hot);
        let dib = &d[4..];
        assert_eq!(u32::from_le_bytes(dib[4..8].try_into().unwrap()), 32);
        assert_eq!(u32::from_le_bytes(dib[8..12].try_into().unwrap()), 64, "the doubled height");
        assert_eq!(u16::from_le_bytes([dib[14], dib[15]]), 1);
        // 40 + palette 8 + XOR 32 rows x 4 + AND 32 rows x 4.
        assert_eq!(dib.len(), 40 + 8 + 128 + 128);
        // The I-beam's hot spot pixel: inverted = AND 1, XOR 1.
        let (x, y) = p.hot;
        let row = (31 - y) as usize;
        let xor = dib[48 + row * 4 + (x / 8) as usize] & (0x80 >> (x % 8));
        let and = dib[48 + 128 + row * 4 + (x / 8) as usize] & (0x80 >> (x % 8));
        assert!(xor != 0 && and != 0);
    }

    #[test]
    fn a_larger_pointer_is_made_in_a_larger_square() {
        let p = picture(Set::Win2000, Role::Arrow, 2);
        assert_eq!(canvas(&p), 64);
        assert_eq!(canvas(&picture(Set::Win2000, Role::Arrow, 1)), 32);
        assert_eq!(canvas(&picture(Set::Win7, Role::AppStarting, 3)), 96);
        let d = dib_bytes(&picture(Set::Win7, Role::Arrow, 1), 0);
        assert_eq!(u16::from_le_bytes([d[14], d[15]]), 32);
        assert_eq!(d.len(), 40 + 32 * 32 * 4 + 32 * 4);
    }

    #[test]
    fn an_animation_becomes_an_ani_file() {
        let p = picture(Set::Win7, Role::Wait, 1);
        let a = ani_bytes(&p);
        assert_eq!(&a[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(a[4..8].try_into().unwrap()) as usize, a.len() - 8);
        assert_eq!(&a[8..12], b"ACON");
        assert_eq!(&a[12..16], b"anih");
        // nFrames, nSteps, the default rate.
        assert_eq!(u32::from_le_bytes(a[24..28].try_into().unwrap()), 18);
        assert_eq!(u32::from_le_bytes(a[28..32].try_into().unwrap()), 18);
        assert_eq!(u32::from_le_bytes(a[48..52].try_into().unwrap()), 3);
        let icons = a.windows(4).filter(|w| w == b"icon").count();
        assert_eq!(icons, 18);
    }
}
