//! Windows 7's network flyout ("View Available Networks", van.dll), which a click on the network
//! icon opens under the 7 style: "Currently connected to:" and the refresh button, each network this PC is connected to
//! (its kind's picture, its name in bold, its access), and "Open Network and Sharing Center" in
//! the link band.
//!
//! Measured on Windows 7 Ultimate SP1 in a virtual machine (2026-12-09) at 96, 120, 144, 168 and
//! 192 DPI with one network, the pointer on the refresh button, pressing it, and on the link; the
//! rows' pitch for more networks follows van.dll's own layout (its UIFILE: 8 rp above and below a
//! row's picture or two lines, whichever is taller).
//!
//! - **The face**: white, `FACE_W` wide; `LIST_TOP` rows above the first network, `PITCH` a
//!   network, then the link band (`BAND_H`, the box of hidden icons' colours); inside the flyouts'
//!   frame, centred on the icon, `overflow::aero_gap` above the bar, as the other flyouts.
//! - **The header**: Segoe UI 9 pt in black, its ink at `HEADER_INK`. **The refresh button**
//!   (24 rp square, `REFRESH_AT`; van.dll's icon 6 at the small icons' size, 4 rp in; under the
//!   pointer Button's hot box fading in four steps as the volume flyout's buttons, pressed its
//!   pressed box and the icon one rp right and down).
//! - **A network**: its kind's picture (pnidui.dll: a house for a home network, Windows 11's
//!   Private) 32 pixels at 96 DPI and 48 above, its name in Segoe UI Bold 9 pt and its access in
//!   Segoe UI 9 pt, both black, at the measured places from the row's top.
//! - **The link**: Segoe UI 9 pt in the link colour, its ink centred and `LINK_INK` rows down the
//!   band, underlined under the pointer.
//!
//! - **The Wi-Fi list** (van.dll's AvailableAdapterListEntry and AvailableNetworkListEntry, under
//!   the connected networks): the adapter's entry (a CCCCCC line, its name in 575757, the expando
//!   button), then each network in range (its name in the link colour, bold when connected,
//!   "Connected" and its signal picture at the right, Explorer's list highlight under the pointer
//!   and when selected); the selected one opens under it "Connect automatically" and the Connect
//!   (or Disconnect) button. Its places follow van.dll's markup in rp (`rp`: MulDiv(n, dpi, 96))
//!   and the sizes of the pictures Windows 7 drew; the pictures were drawn by the contributor's VM itself.
//! - **Folding**: a click on the adapter's entry (van.dll's VanUiAdapterTileButton, the whole
//!   line; its expando is not a button of its own) folds its networks away and shows the collapsed
//!   expando (LISTVIEW 8; expanded, 9), a second unfolds them; under the pointer the line wears the
//!   list's hot highlight and the expando its hot state, pressed the selected-hot one and its
//!   pressed state (van.dll's AeroStyle). Folded for as long as the flyout stays open.
//! - **The radio off** (a deliberate addition: Windows 7 left a radio-off adapter out of the list
//!   and offered "Turn on wireless capability" only from Network Diagnostics, WLanHC.dll 1009 and
//!   1608, which Windows 11 has not): the adapter's entry, then "Wireless capability is turned off"
//!   and the repair's words as a link that turns the radio on.
//! - **Not connected**: "Not connected" for the header, and under it whether connections are
//!   available (van.dll.mui 2005, 2002, 2001).
//!
//! PROVISIONAL: the rows' pitch with two networks or more (from van.dll's layout, not seen), the
//! pictures of the kinds the contributor's VM did not show (work, public, domain). The whole Wi-Fi list: the contributor's VM
//! has no Wi-Fi adapter, so it is van.dll's markup and the theme's pictures put together, never seen
//! whole; the radio-off lines' places, and the folding's states (the tile's hot and pressed looks
//! given to the expando too); the not-connected lines' places (the connected ones' are used) and their picture (left out).

use super::{Dpi, Press, flyout, overflow};
use crate::art::{Look, Pic};
use crate::fb::{Framebuffer, Rect};

/// The face's width, the rows above the first network, a network's rows, the band's rows.
const FACE_W: [i32; 5] = [264, 331, 397, 464, 530];
const LIST_TOP: [i32; 5] = [25, 32, 38, 44, 50];
const PITCH: [i32; 5] = [48, 68, 74, 88, 96];
const BAND_H: [i32; 5] = [41, 54, 65, 78, 86];
/// The header's ink (its left column and top row).
const HEADER_INK: [(i32, i32); 5] = [(12, 12), (15, 16), (18, 18), (21, 22), (24, 25)];
/// The refresh button's box (left column, top row; 24 rp square) and its icon's size.
const REFRESH_AT: [(i32, i32); 5] = [(237, 2), (297, 3), (356, 3), (417, 4), (476, 4)];
/// A network's picture (left column and top row from the row's top), and its name's and access's
/// ink (left column, top row from the row's top).
const PICTURE_AT: [(i32, i32); 5] = [(10, 8), (13, 10), (15, 13), (18, 20), (20, 24)];
const NAME_INK: [(i32, i32); 5] = [(50, 12), (71, 19), (76, 18), (81, 22), (85, 24)];
const ACCESS_INK: [(i32, i32); 5] = [(50, 27), (71, 39), (75, 44), (80, 53), (84, 57)];
/// The link's ink's top row and the underline's row, down the band.
const LINK_INK: [i32; 5] = [17, 23, 27, 33, 36];
const UNDERLINE: [i32; 5] = [27, 35, 43, 51, 56];
/// The words, as van.dll.mui has them (strings 2004 and 2100).
pub const HEADER: &str = "Currently connected to:";
pub const LINK: &str = "Open Network and Sharing Center";
const INK: u32 = 0xFF00_0000;
/// No network connected: the header and its line (van.dll.mui 2005, 2002, 2001).
const NOT_CONNECTED: &str = "Not connected";
const AVAILABLE: &str = "Connections are available";
const NONE_AVAILABLE: &str = "No connections are available";
/// The Wi-Fi list's words: Windows 7's name of the first Wi-Fi connection, the connected network's
/// status (WlanMM.dll 208), the expanded row's (van.dll.mui 3003, 3001, 3002).
const ADAPTER: &str = "Wireless Network Connection";
const CONNECTED: &str = "Connected";
const AUTO: &str = "Connect automatically";
const CONNECT: &str = "Connect";
const DISCONNECT: &str = "Disconnect";
/// The radio off: Network Diagnostics' problem and repair (WLanHC.dll.mui 1009, 1608).
const TURNED_OFF: &str = "Wireless capability is turned off";
pub const TURN_ON: &str = "Turn on wireless capability";
/// Location access denied (Windows 11 counts the list as location use): why the list is empty, and
/// the link to Windows' own list (Bevel95's words, no Windows 7 counterpart).
const DENIED: &str = "No list: location access is off";
pub const OPEN_LIST: &str = "Open Windows' network list";
/// The adapter's line (gtc(CONTROLPANEL, 17, 0)) and name (gtc(Flyout, 2, 0)) colours.
const ADAPTER_LINE: u32 = 0xFFCC_CCCC;
const ADAPTER_INK: u32 = 0xFF57_5757;
/// The pictures' sizes Windows 7 drew per scale: the expando button, the check box, the signal.
const EXPANDO: [i32; 5] = [15, 19, 23, 23, 23];
const CHECK: [i32; 5] = [13, 16, 20, 20, 20];
const SIGNAL: [i32; 5] = [24, 32, 32, 48, 48];
/// The Connect button's size, as its pictures were drawn.
const BUTTON: [(i32, i32); 5] = [(69, 23), (84, 30), (101, 37), (119, 44), (137, 48)];

/// The refresh icon, and the whole button hot (rows above) and pressed (below, its icon one rp
/// right and down; at 144 DPI DirectUI squeezes it to 23 pixels), per scale.
const REFRESH_ICON: [Pic; 5] = [
    crate::art::pic_exactly::<{ 16 * 16 * 4 }>("seven/net-refresh-16", Look::Win7),
    crate::art::pic_exactly::<{ 20 * 20 * 4 }>("seven/net-refresh-20", Look::Win7),
    crate::art::pic_exactly::<{ 24 * 24 * 4 }>("seven/net-refresh-24", Look::Win7),
    crate::art::pic_exactly::<{ 28 * 28 * 4 }>("seven/net-refresh-28", Look::Win7),
    crate::art::pic_exactly::<{ 32 * 32 * 4 }>("seven/net-refresh-32", Look::Win7),
];
const REFRESH_BOX: [Pic; 5] = [
    crate::art::pic_exactly::<{ 24 * 48 * 4 }>("seven/net-refresh-box-96", Look::Win7),
    crate::art::pic_exactly::<{ 30 * 60 * 4 }>("seven/net-refresh-box-120", Look::Win7),
    crate::art::pic_exactly::<{ 36 * 72 * 4 }>("seven/net-refresh-box-144", Look::Win7),
    crate::art::pic_exactly::<{ 42 * 84 * 4 }>("seven/net-refresh-box-168", Look::Win7),
    crate::art::pic_exactly::<{ 48 * 96 * 4 }>("seven/net-refresh-box-192", Look::Win7),
];
/// The list's highlight (Explorer::LISTVIEW 1: hot, selected with the focus, selected and hot; 7x74
/// at every scale, its 3-pixel edges kept when stretched).
const ITEM: [Pic; 3] = [
    crate::art::pic_exactly::<{ 7 * 74 * 4 }>("seven/wifi-item-2", Look::Win7),
    crate::art::pic_exactly::<{ 7 * 74 * 4 }>("seven/wifi-item-3", Look::Win7),
    crate::art::pic_exactly::<{ 7 * 74 * 4 }>("seven/wifi-item-6", Look::Win7),
];
/// The expando button, 15, 19 and 23 pixels: collapsed (LISTVIEW 8) and expanded (9), each normal,
/// hot, pressed.
macro_rules! expandos {
    ($px:literal) => {
        [
            [
                crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-expando-8-1-", $px), Look::Win7),
                crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-expando-8-2-", $px), Look::Win7),
                crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-expando-8-3-", $px), Look::Win7),
            ],
            [
                crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-expando-", $px), Look::Win7),
                crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-expando-9-2-", $px), Look::Win7),
                crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-expando-9-3-", $px), Look::Win7),
            ],
        ]
    };
}
const EXPANDO_PIC: [[[Pic; 3]; 2]; 3] = [expandos!(15), expandos!(19), expandos!(23)];
/// The check box (Button 3: unchecked normal, hot, pressed, checked normal, hot, pressed), 13, 16
/// and 20 pixels.
macro_rules! checks {
    ($px:literal) => {
        [
            crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-check-1-", $px), Look::Win7),
            crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-check-2-", $px), Look::Win7),
            crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-check-3-", $px), Look::Win7),
            crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-check-5-", $px), Look::Win7),
            crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-check-6-", $px), Look::Win7),
            crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-check-7-", $px), Look::Win7),
        ]
    };
}
const CHECK_PIC: [[Pic; 6]; 3] = [checks!(13), checks!(16), checks!(20)];
/// The push button (Button 1: hot, pressed, default) at the Connect button's size, per scale.
macro_rules! buttons {
    ($dpi:literal, $w:literal, $h:literal) => {
        [
            crate::art::pic_exactly::<{ $w * $h * 4 }>(concat!("seven/wifi-button-2-", $dpi), Look::Win7),
            crate::art::pic_exactly::<{ $w * $h * 4 }>(concat!("seven/wifi-button-3-", $dpi), Look::Win7),
            crate::art::pic_exactly::<{ $w * $h * 4 }>(concat!("seven/wifi-button-5-", $dpi), Look::Win7),
        ]
    };
}
const BUTTON_PIC: [[Pic; 3]; 5] = [buttons!(96, 69, 23), buttons!(120, 84, 30), buttons!(144, 101, 37), buttons!(168, 119, 44), buttons!(192, 137, 48)];
/// WlanMM.dll's signal pictures (0 to 5 bars; secured, then open with its shield), 24, 32, 48.
macro_rules! signals {
    ($px:literal, $kind:literal) => {
        [
            crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-signal-", $kind, "0-", $px), Look::Win7),
            crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-signal-", $kind, "1-", $px), Look::Win7),
            crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-signal-", $kind, "2-", $px), Look::Win7),
            crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-signal-", $kind, "3-", $px), Look::Win7),
            crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-signal-", $kind, "4-", $px), Look::Win7),
            crate::art::pic_exactly::<{ $px * $px * 4 }>(concat!("seven/wifi-signal-", $kind, "5-", $px), Look::Win7),
        ]
    };
}
const SIGNAL_PIC: [[[Pic; 6]; 3]; 2] =
    [[signals!(24, ""), signals!(32, ""), signals!(48, "")], [signals!(24, "open-"), signals!(32, "open-"), signals!(48, "open-")]];
/// The kinds' pictures, 32 and 48 pixels.
const HOME: [Pic; 2] = [
    crate::art::pic_exactly::<{ 32 * 32 * 4 }>("seven/net-home-32", Look::Win7),
    crate::art::pic_exactly::<{ 48 * 48 * 4 }>("seven/net-home-48", Look::Win7),
];
const WORK: [Pic; 2] = [
    crate::art::pic_exactly::<{ 32 * 32 * 4 }>("seven/net-work-32", Look::Win7),
    crate::art::pic_exactly::<{ 48 * 48 * 4 }>("seven/net-work-48", Look::Win7),
];
const PUBLIC: [Pic; 2] = [
    crate::art::pic_exactly::<{ 32 * 32 * 4 }>("seven/net-public-32", Look::Win7),
    crate::art::pic_exactly::<{ 48 * 48 * 4 }>("seven/net-public-48", Look::Win7),
];

/// A network's kind, as Windows 7 named them (Windows 11's Private shows as Home).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Home,
    Work,
    Public,
    Domain,
}

/// What a network reaches, in van.dll.mui's words (strings 3011 to 3015).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Internet,
    NoInternet,
    InternetAndDomain,
    DomainOnly,
    None,
}

impl Access {
    pub fn words(self) -> &'static str {
        match self {
            Access::Internet => "Internet access",
            Access::NoInternet => "No Internet access",
            Access::InternetAndDomain => "Internet and domain access",
            Access::DomainOnly => "Domain access only",
            Access::None => "No network access",
        }
    }
}

/// A network this PC is connected to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connected {
    pub name: String,
    pub kind: Kind,
    pub access: Access,
}

/// A Wi-Fi network in range, as the list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InRange {
    pub name: String,
    /// 0 to 5 (`bars`).
    pub bars: u8,
    pub secured: bool,
    pub connected: bool,
}

/// The Wi-Fi list as last published, with the number of the reading it came from (readings are
/// numbered as they start): a reading that ends after a later-started one was published is dropped,
/// so an older worker never puts back what a newer one replaced (an outside review of 2026-12-12,
/// finding 31). `value` carries everything an action needs (each network's adapter, profile and
/// security), not only what the rows show.
#[derive(Debug)]
pub struct Readings<T> {
    published: u64,
    pub value: T,
}

impl<T> Readings<T> {
    pub const fn new(value: T) -> Readings<T> {
        Readings { published: 0, value }
    }

    /// Publishes `value` of reading `read`; false (dropped) when a later-started reading was
    /// published already.
    pub fn publish(&mut self, read: u64, value: T) -> bool {
        if read <= self.published {
            return false;
        }
        self.published = read;
        self.value = value;
        true
    }
}

/// A Wi-Fi reading arrived while the flyout is open: whether it is laid out and drawn again (only
/// when what it shows changed: `shown` rows and the radio and refusal notes), and the selected row
/// kept by its name. The records behind the rows are taken in either case (finding 31: a network
/// forgotten in Windows keeps its row and bars, but no longer its profile, and Connect must know).
pub fn list_read(was: &[InRange], was_notes: (bool, bool), selected: Option<usize>, now: &[InRange], now_notes: (bool, bool)) -> (bool, Option<usize>) {
    let redraw = was != now || was_notes != now_notes;
    let name = selected.and_then(|k| was.get(k)).map(|n| &n.name);
    (redraw, name.and_then(|name| now.iter().position(|n| &n.name == name)))
}

/// Windows 7's bars for a signal quality of 0 to 100 (WlanMM.dll): none at 0, else a fifth's worth
/// and one more, at most five (1..=19 one, 80..=100 five).
pub fn bars(quality: u8) -> u8 {
    if quality == 0 { 0 } else { (5 * u32::from(quality.min(100)) / 100 + 1).min(5) as u8 }
}

/// The flyout's parts a pointer reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Refresh,
    Link,
    /// A Wi-Fi network's row, its "Connect automatically" box, its Connect or Disconnect button.
    Wifi(usize),
    AutoConnect,
    Connect,
    /// The adapter's entry (folds and unfolds its networks), the radio-off link (or, location
    /// access denied, the link to Windows' list).
    Adapter,
    TurnOn,
}

/// The Wi-Fi list to lay out: the networks in range, the selected one, folded away, the radio off,
/// location access denied (the list could not be read).
#[derive(Clone, Copy, Debug, Default)]
pub struct WifiList<'a> {
    pub networks: &'a [InRange],
    pub selected: Option<usize>,
    pub folded: bool,
    pub radio_off: bool,
    pub denied: bool,
}

/// The Wi-Fi list's places: its adapter's entry's top, how many of its networks show (as many as
/// fit), the selected one (opened under its row), its box with its words and its button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WifiLayout {
    pub top: i32,
    pub shown: usize,
    pub selected: Option<usize>,
    pub auto: Rect,
    pub button: Rect,
    /// The adapter's entry (below its line), folded, and the radio-off link's words (location
    /// access denied: the link to Windows' list).
    pub header: Rect,
    pub folded: bool,
    pub turn_on: Option<Rect>,
    pub denied: bool,
}

/// Where everything of the flyout goes, from its window's top-left corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkLayout {
    pub dpi: Dpi,
    pub width: i32,
    pub height: i32,
    /// The frame round the face: `flyout::border` under Aero, 1 under Basic.
    pub edge: i32,
    /// How many networks it lists.
    pub rows: usize,
    pub band: Rect,
    pub refresh: Rect,
    /// The link's words (where a click opens the Sharing Center), where its letters are drawn
    /// from, and its underline (under the ink, its last column left out).
    pub link: Rect,
    pub link_at: (i32, i32),
    pub underline: Rect,
    /// The Wi-Fi list, when an adapter sees networks.
    pub wifi: Option<WifiLayout>,
}

/// The tables' column for `dpi`.
fn col(dpi: Dpi) -> usize {
    (dpi.quarters() - 4).clamp(0, 4) as usize
}

/// van.dll's relative pixels at the column's scale: MulDiv(n, dpi, 96).
fn rp(i: usize, n: i32) -> i32 {
    (n * (96 + 24 * i as i32) + 48) / 96
}

/// The Wi-Fi list's heights at `dpi`: the adapter's entry, a network's row, and what the selected
/// one opens under its row.
fn wifi_heights(dpi: Dpi) -> (i32, i32, i32) {
    let (i, t) = (col(dpi), dpi.letters(false).height);
    let entry = rp(i, 1) + rp(i, 8) + t.max(EXPANDO[i]) + rp(i, 8);
    let line = (rp(i, 4) + t).max(SIGNAL[i]);
    let row = rp(i, 3) + rp(i, 24).max(line) + rp(i, 3);
    let block = (rp(i, 3) + CHECK[i].max(t)).max(t + 2 * rp(i, 4));
    (entry, row, rp(i, 3) + block + rp(i, 6))
}

/// The flyout at `dpi` for `rows` networks (at least one row's room, as Windows 7 keeps), with the
/// Wi-Fi list `wifi` (its networks and the selected one) as far as the face stays within `room`
/// pixels high, inside a frame of `edge` pixels each side.
pub fn layout(dpi: Dpi, edge: i32, rows: usize, wifi: Option<WifiList>, room: i32) -> NetworkLayout {
    let i = col(dpi);
    let q = dpi.quarters();
    let list = PITCH[i] * rows.max(1) as i32;
    let font = dpi.letters(false);
    // shortcut: networks past the room are left out (Windows 7 scrolls them); upgrade with a scroll bar.
    let (entry, row, opened) = wifi_heights(dpi);
    let off_h = 2 * font.height + 2 * rp(i, 8) + rp(i, 4);
    let wifi = wifi.filter(|w| !w.networks.is_empty() || w.radio_off || w.denied).map(|w| {
        let (networks, selected) = (w.networks, w.selected.filter(|_| !w.folded));
        let fixed = LIST_TOP[i] + list + BAND_H[i] + entry;
        let mut shown = if w.folded { 0 } else { networks.len() };
        let height = |shown: usize| fixed + row * shown as i32 + if selected.is_some_and(|s| s < shown) { opened } else { 0 };
        while shown > 1 && height(shown) > room {
            shown -= 1;
        }
        let selected = selected.filter(|&s| s < shown);
        let top = edge + LIST_TOP[i] + list;
        let block = selected.map_or(0, |s| top + entry + row * (s as i32 + 1) + rp(i, 3));
        let label = if selected.is_some_and(|s| networks[s].connected) { DISCONNECT } else { CONNECT };
        let bw = font.measure(label) + 2 * rp(i, 8) + 2 * rp(i, 4);
        let ch = CHECK[i].max(font.height);
        let auto_x = edge + rp(i, 8) + rp(i, 1);
        let name_x = edge + rp(i, 8) + rp(i, 3);
        let denied = w.denied && !w.radio_off;
        let words = if denied { OPEN_LIST } else { TURN_ON };
        let turn_on = ((w.radio_off || denied) && !w.folded)
            .then(|| Rect::new(name_x, top + entry + rp(i, 8) + font.height + rp(i, 4), font.measure(words), font.height));
        WifiLayout {
            top,
            shown,
            selected,
            auto: Rect::new(auto_x, block + rp(i, 3), CHECK[i] + rp(i, 3) + font.measure(AUTO), ch),
            button: Rect::new(edge + FACE_W[i] - rp(i, 10) - bw, block, bw, font.height + 2 * rp(i, 4)),
            header: Rect::new(edge, top + rp(i, 1), FACE_W[i], entry - rp(i, 1)),
            folded: w.folded,
            turn_on,
            denied,
        }
    });
    let wifi_h = wifi.map_or(0, |w| {
        entry + row * w.shown as i32 + if w.selected.is_some() { opened } else { 0 } + if w.turn_on.is_some() { off_h } else { 0 }
    });
    let face_h = LIST_TOP[i] + list + wifi_h + BAND_H[i];
    let band = Rect::new(edge, edge + LIST_TOP[i] + list + wifi_h, FACE_W[i], BAND_H[i]);
    let (dx, dy) = overflow::ink_offset(font, LINK);
    let ink_w = ink_width(font, LINK);
    let link_at = (edge + (FACE_W[i] - ink_w + 1) / 2 - dx, band.y + LINK_INK[i] - dy);
    NetworkLayout {
        dpi,
        width: FACE_W[i] + 2 * edge,
        height: face_h + 2 * edge,
        edge,
        rows,
        band,
        refresh: Rect::new(edge + REFRESH_AT[i].0, edge + REFRESH_AT[i].1, 6 * q, 6 * q),
        link: Rect::new(link_at.0, link_at.1, font.measure(LINK), font.height),
        link_at,
        underline: Rect::new(link_at.0 + dx, band.y + UNDERLINE[i], ink_w - 1, 1),
        wifi,
    }
}

/// The Wi-Fi network `k`'s row (with what it opens when selected).
pub fn wifi_row(l: &NetworkLayout, w: &WifiLayout, k: usize) -> Rect {
    let i = col(l.dpi);
    let (entry, row, opened) = wifi_heights(l.dpi);
    let below = w.selected.is_some_and(|s| s < k);
    let y = w.top + entry + row * k as i32 + if below { opened } else { 0 };
    Rect::new(l.edge, y, FACE_W[i], row + if w.selected == Some(k) { opened } else { 0 })
}

/// Where a stretched theme picture's pixel `k` of `d` comes from in its `n`: the 3-pixel edges kept,
/// the middle sampled nearest at pixel centres (measured on the list's highlight at 20 to 120 rows).
fn stretch_src(n: i32, d: i32, k: i32) -> i32 {
    if k < 3 {
        k
    } else if k >= d - 3 {
        n - (d - k)
    } else {
        3 + (2 * (k - 3) + 1) * (n - 6) / (2 * (d - 6)).max(1)
    }
}

/// Draws `pic` (`pw` x `ph`, straight alpha) stretched over `r` (`stretch_src`).
fn draw_stretched(fb: &mut Framebuffer, pic: &[u8], (pw, ph): (i32, i32), r: Rect) {
    let pixels = (0..r.h)
        .flat_map(|y| (0..r.w).map(move |x| (stretch_src(pw, r.w, x), stretch_src(ph, r.h, y))))
        .map(|(sx, sy)| straight(pic, pw, sx, sy))
        .collect();
    fb.draw_icon(&crate::fb::Icon { width: r.w, height: r.h, pixels }, r.x, r.y);
}

/// `text` cut to `w` pixels with "..." at its end, as DT_END_ELLIPSIS.
fn ellipsized(font: &crate::text::Font, text: &str, w: i32) -> String {
    if font.measure(text) <= w {
        return text.to_string();
    }
    let mut cut: String = text.to_string();
    while !cut.is_empty() && font.measure(&format!("{cut}...")) > w {
        cut.pop();
    }
    format!("{cut}...")
}

/// The columns `text`'s ink covers.
fn ink_width(font: &crate::text::Font, text: &str) -> i32 {
    let mut fb = Framebuffer::new(font.measure(text) + 4, font.height + 4, 0);
    font.draw(&mut fb, 0, 0, text, INK);
    let ink: Vec<i32> = (0..fb.width).filter(|&x| (0..fb.height).any(|y| fb.get(x, y) != 0)).collect();
    ink.last().map_or(0, |last| last - ink[0] + 1)
}

/// The part under the point (x, y) of the window.
pub fn part_at(l: &NetworkLayout, x: i32, y: i32) -> Option<Part> {
    if l.refresh.contains(x, y) {
        return Some(Part::Refresh);
    }
    if l.link.contains(x, y) {
        return Some(Part::Link);
    }
    let w = l.wifi?;
    if w.header.contains(x, y) {
        return Some(Part::Adapter);
    }
    if w.turn_on.is_some_and(|r| r.contains(x, y)) {
        return Some(Part::TurnOn);
    }
    if w.selected.is_some() && w.button.contains(x, y) {
        return Some(Part::Connect);
    }
    if w.selected.is_some() && w.auto.contains(x, y) {
        return Some(Part::AutoConnect);
    }
    (0..w.shown).find(|&k| wifi_row(l, &w, k).contains(x, y)).map(Part::Wifi)
}

/// What the flyout shows besides its networks: the refresh button's box (as
/// `seven_bar::tray_boxes`), the link underlined.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct State {
    pub refresh: (Press, u8),
    pub link_hot: bool,
    /// The Wi-Fi network under the pointer, "Connect automatically" (ticked, its box's look) and
    /// the button's look.
    pub wifi_hot: Option<usize>,
    pub auto: bool,
    pub auto_press: Press,
    pub button: Press,
    /// The adapter's entry's look (the pointer on it, held), the radio-off link underlined.
    pub adapter: Press,
    pub turn_on_hot: bool,
}

/// A pixel of a straight-alpha picture `w` wide.
fn straight(pic: &[u8], w: i32, x: i32, y: i32) -> u32 {
    let i = ((y * w + x) * 4) as usize;
    u32::from_be_bytes([pic[i + 3], pic[i], pic[i + 1], pic[i + 2]])
}

/// Draws `text` so that its ink starts at (x, y) as `measured`'s did in Windows 7's captures (the
/// letters' cell placed as that string's: another string's first letter keeps its own bearing).
fn draw_from_ink(fb: &mut Framebuffer, font: &crate::text::Font, (x, y): (i32, i32), measured: &str, text: &str) {
    let (dx, dy) = overflow::ink_offset(font, measured);
    font.draw(fb, x - dx, y - dy, text, INK);
}

/// Paints the face and what is on it into `fb` at the layout's place (the Basic frame round it when
/// the edge is 1).
pub fn paint(fb: &mut Framebuffer, l: &NetworkLayout, networks: &[Connected], wifi: &[InRange], s: &State) {
    let i = col(l.dpi);
    let e = l.edge;
    let q = l.dpi.quarters();
    fb.fill(Rect::new(e, e, l.width - 2 * e, l.height - 2 * e), overflow::FACE);
    overflow::paint_band(fb, l.band);
    let font = l.dpi.letters(false);
    let bold = crate::text::segoe_bold(l.dpi.segoe_px());
    let header = if networks.is_empty() { NOT_CONNECTED } else { HEADER };
    draw_from_ink(fb, font, (e + HEADER_INK[i].0, e + HEADER_INK[i].1), HEADER, header);
    if networks.is_empty() {
        let line = if wifi.is_empty() { NONE_AVAILABLE } else { AVAILABLE };
        let (x, y) = ACCESS_INK[i];
        draw_from_ink(fb, font, (e + x, e + LIST_TOP[i] + y), "Internet access", line);
    }
    if let Some(w) = l.wifi {
        paint_wifi(fb, l, &w, wifi, s);
    }
    // The refresh button: its icon on the face, the whole hot or pressed button over it, `lit` of
    // 255 of it.
    let r = l.refresh;
    let icon = crate::luna::icon_of(REFRESH_ICON[i].bytes(), 4 * q);
    fb.draw_icon(&icon, r.x + q, r.y + q);
    let (press, lit) = s.refresh;
    if press != Press::Normal {
        let row0 = if press == Press::Pressed { r.h } else { 0 };
        let pic = REFRESH_BOX[i].bytes();
        for y in 0..r.h {
            for x in 0..r.w {
                let under = fb.get(r.x + x, r.y + y);
                fb.set(r.x + x, r.y + y, super::mix(under, straight(pic, r.w, x, row0 + y), lit));
            }
        }
    }
    // The networks.
    let size = if i == 0 { 0 } else { 1 };
    for (k, n) in networks.iter().enumerate() {
        let top = e + LIST_TOP[i] + PITCH[i] * k as i32;
        let pic = match n.kind {
            Kind::Home => HOME[size],
            // PROVISIONAL: a domain network as a work one (pnidui.dll has no other building).
            Kind::Work | Kind::Domain => WORK[size],
            Kind::Public => PUBLIC[size],
        };
        let px = if size == 0 { 32 } else { 48 };
        fb.draw_icon(&crate::luna::icon_of(pic.bytes(), px), e + PICTURE_AT[i].0, top + PICTURE_AT[i].1);
        let (nx, ny) = NAME_INK[i];
        draw_from_ink(fb, bold, (e + nx, top + ny), "Network", &n.name);
        let (ax, ay) = ACCESS_INK[i];
        draw_from_ink(fb, font, (e + ax, top + ay), "Internet access", n.access.words());
    }
    // The link, underlined under the pointer.
    font.draw(fb, l.link_at.0, l.link_at.1, LINK, overflow::LINK);
    if s.link_hot {
        fb.fill(l.underline, overflow::LINK);
    }
    if e == 1 {
        fb.frame(Rect::new(0, 0, l.width, l.height), overflow::FRAME, overflow::FRAME);
    }
}

/// The Wi-Fi list: the adapter's entry, its networks, the selected one opened.
fn paint_wifi(fb: &mut Framebuffer, l: &NetworkLayout, w: &WifiLayout, wifi: &[InRange], s: &State) {
    let i = col(l.dpi);
    let (e, face_w) = (l.edge, FACE_W[i]);
    let font = l.dpi.letters(false);
    let bold = crate::text::segoe_bold(l.dpi.segoe_px());
    let size = |px: i32| match px { 13 | 15 | 24 => 0, 16 | 19 | 32 => 1, _ => 2 };
    // The adapter's entry: its line, its highlight, its name, the expando button.
    fb.fill(Rect::new(e, w.top, face_w, rp(i, 1)), ADAPTER_LINE);
    let tile = w.top + rp(i, 1);
    let press = match s.adapter { Press::Normal => 0, Press::Hot => 1, Press::Pressed => 2 };
    if press > 0 {
        draw_stretched(fb, ITEM[if press == 1 { 0 } else { 2 }].bytes(), (7, 74), w.header);
    }
    let expando_x = e + face_w - rp(i, 8) - EXPANDO[i];
    let name_x = e + rp(i, 8) + rp(i, 3);
    font.draw(fb, name_x, tile + rp(i, 8), &ellipsized(font, ADAPTER, expando_x - name_x), ADAPTER_INK);
    let expando = crate::luna::icon_of(EXPANDO_PIC[size(EXPANDO[i])][usize::from(!w.folded)][press].bytes(), EXPANDO[i]);
    fb.draw_icon(&expando, expando_x, tile + rp(i, 8) + (font.height.max(EXPANDO[i]) - EXPANDO[i]) / 2);
    if let Some(r) = w.turn_on {
        let (why, link) = if w.denied { (DENIED, OPEN_LIST) } else { (TURNED_OFF, TURN_ON) };
        font.draw(fb, r.x, r.y - font.height - rp(i, 4), why, INK);
        font.draw(fb, r.x, r.y, link, overflow::LINK);
        if s.turn_on_hot {
            fb.fill(Rect::new(r.x, r.y + font.height - 1, r.w, 1), overflow::LINK);
        }
    }
    let line = (rp(i, 4) + font.height).max(SIGNAL[i]);
    let content = rp(i, 24).max(line);
    for (k, n) in wifi.iter().enumerate().take(w.shown) {
        let r = wifi_row(l, w, k);
        let selected = w.selected == Some(k);
        let hot = s.wifi_hot == Some(k);
        let item = match (selected, hot) {
            (true, true) => Some(2),
            (true, false) => Some(1),
            (false, true) => Some(0),
            (false, false) => None,
        };
        if let Some(item) = item {
            draw_stretched(fb, ITEM[item].bytes(), (7, 74), r);
        }
        // The signal picture at the right, "Connected" left of it, the name up to them.
        let icon_y = r.y + rp(i, 3) + (content - line) / 2;
        let gap = rp(i, 10) + SIGNAL[i] + rp(i, 6);
        let signal = SIGNAL_PIC[usize::from(!n.secured)][size(SIGNAL[i])][usize::from(n.bars.min(5))];
        fb.draw_icon(&crate::luna::icon_of(signal.bytes(), SIGNAL[i]), e + face_w - rp(i, 10) - SIGNAL[i], icon_y);
        let status_w = if n.connected { font.measure(CONNECTED) } else { 0 };
        if n.connected {
            font.draw(fb, e + face_w - gap - status_w, icon_y + rp(i, 4), CONNECTED, INK);
        }
        let face = if n.connected { bold } else { font };
        let name_x = e + rp(i, 8);
        let room = e + face_w - gap - status_w - rp(i, 6) - name_x;
        face.draw(fb, name_x, r.y + rp(i, 3) + (rp(i, 24) - face.height) / 2, &ellipsized(face, &n.name, room), overflow::LINK);
        if !selected {
            continue;
        }
        // Opened: "Connect automatically" (not for the connected one, which has only Disconnect)
        // and the button, its words centred.
        if !n.connected {
            let a = w.auto;
            let look = 3 * usize::from(s.auto) + match s.auto_press { Press::Normal => 0, Press::Hot => 1, Press::Pressed => 2 };
            let check = crate::luna::icon_of(CHECK_PIC[size(CHECK[i])][look].bytes(), CHECK[i]);
            fb.draw_icon(&check, a.x, a.y + (a.h - CHECK[i]) / 2);
            font.draw(fb, a.x + CHECK[i] + rp(i, 3), a.y + (a.h - font.height) / 2, AUTO, INK);
        }
        let b = w.button;
        let look = match s.button { Press::Hot => 0, Press::Pressed => 1, Press::Normal => 2 };
        draw_stretched(fb, BUTTON_PIC[i][look].bytes(), BUTTON[i], b);
        let label = if n.connected { DISCONNECT } else { CONNECT };
        font.draw(fb, b.x + (b.w - font.measure(label)) / 2, b.y + rp(i, 4), label, INK);
    }
}

/// Paints the Aero flyout into `fb`, the window's picture with DWM's shadow round it (as
/// `volume::paint_aero`).
#[allow(clippy::too_many_arguments)]
pub fn paint_aero(
    fb: &mut Framebuffer,
    l: &NetworkLayout,
    glass: &Framebuffer,
    at: (i32, i32),
    screen: (i32, i32),
    networks: &[Connected],
    wifi: &[InRange],
    s: &State,
) {
    let [left, top, ..] = flyout::SHADOW;
    flyout::paint(fb, l.dpi, left, top, l.width, l.height, glass, at, screen);
    let mut window = Framebuffer::new(l.width, l.height, 0);
    paint(&mut window, l, networks, wifi, s);
    let e = l.edge;
    fb.blit_part(&window, Rect::new(e, e, l.width - 2 * e, l.height - 2 * e), left + e, top + e);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An outside review of 2026-12-12, finding 31: a reading that started before another but ends
    /// after it is dropped; and a reading whose rows look the same is not drawn again, but its
    /// records are still the ones the flyout acts on (the platform takes them in any case), the
    /// selection kept by its name.
    #[test]
    fn a_wifi_reading_is_published_newest_first_and_its_records_always_taken() {
        let mut list = Readings::new(vec!["none"]);
        assert!(list.publish(2, vec!["newer"]));
        assert!(!list.publish(1, vec!["older"]), "started first, ended last: dropped");
        assert_eq!(list.value, ["newer"]);
        assert!(list.publish(3, vec!["newest"]));
        let row = |name: &str| InRange { name: name.into(), bars: 3, secured: true, connected: false };
        let rows = [row("Home"), row("Cafe")];
        // The same rows (a profile forgotten in Windows changes nothing they show): not drawn again.
        assert_eq!(list_read(&rows, (false, false), Some(1), &rows, (false, false)), (false, Some(1)));
        // Another order: drawn again, the selection follows its name.
        let swapped = [row("Cafe"), row("Home")];
        assert_eq!(list_read(&rows, (false, false), Some(1), &swapped, (false, false)), (true, Some(0)));
        assert_eq!(list_read(&rows, (false, false), Some(0), &rows[1..], (true, false)), (true, None), "gone: no selection");
    }

    const DPIS: [Dpi; 5] = [Dpi::P100, Dpi::P125, Dpi::P150, Dpi::P175, Dpi::P200];

    /// The faces Windows 7 drew with one network (inside DWM's frame): their size and band.
    #[test]
    fn the_flyout_is_laid_out_as_windows_7s() {
        let faces = [(264, 114, 73), (331, 154, 100), (397, 177, 112), (464, 210, 132), (530, 232, 146)];
        for (dpi, (w, h, band)) in DPIS.into_iter().zip(faces) {
            let e = flyout::border(dpi);
            let l = layout(dpi, e, 1, None, i32::MAX);
            assert_eq!((l.width - 2 * e, l.height - 2 * e, l.band.y - e), (w, h, band), "{dpi:?}");
            assert_eq!(layout(dpi, e, 0, None, i32::MAX).height, l.height, "no network: one row's room");
            assert_eq!(layout(dpi, e, 1, Some(WifiList::default()), i32::MAX), l, "no Wi-Fi network: no list");
        }
        let l = layout(Dpi::P100, 0, 2, None, i32::MAX);
        assert_eq!(l.band.y, 73 + 48);
        assert_eq!(l.refresh, Rect::new(237, 2, 24, 24));
        assert_eq!(part_at(&l, 240, 10), Some(Part::Refresh));
        assert_eq!(part_at(&l, l.link.x + 3, l.link.y + 3), Some(Part::Link));
        assert_eq!(part_at(&l, 2, 2), None);
    }

    fn net(name: &str, connected: bool) -> InRange {
        InRange { name: name.into(), bars: 3, secured: true, connected }
    }

    fn list(networks: &[InRange], selected: Option<usize>) -> Option<WifiList<'_>> {
        Some(WifiList { networks, selected, ..WifiList::default() })
    }

    /// The Wi-Fi list's heights from van.dll's markup (the capture agent's table): the adapter's
    /// entry 32 / 41 / 51 / 60 / 66, a row 30 / 40 / 46 / 58 / 60, the selected one 62 / 82 / 97 /
    /// 118 / 126; the Connect button 69 / 84 / 101 / 119 / 137 by 23 / 30 / 37 / 44 / 48.
    #[test]
    fn the_wifi_list_follows_van_dlls_markup() {
        let entries = [32, 41, 51, 60, 66];
        let rows = [30, 40, 46, 58, 60];
        let opened = [62, 82, 97, 118, 126];
        let buttons = [(69, 23), (84, 30), (101, 37), (119, 44), (137, 48)];
        let three = [net("A", true), net("B", false), net("C", false)];
        for (k, dpi) in DPIS.into_iter().enumerate() {
            let base = layout(dpi, 0, 1, None, i32::MAX).height;
            assert_eq!(layout(dpi, 0, 1, list(&three[..1], None), i32::MAX).height, base + entries[k] + rows[k], "{dpi:?}: one");
            let l = layout(dpi, 0, 1, list(&three, None), i32::MAX);
            assert_eq!(l.height, base + entries[k] + 3 * rows[k], "{dpi:?}: three");
            let l = layout(dpi, 0, 1, list(&three, Some(1)), i32::MAX);
            assert_eq!(l.height, base + entries[k] + 2 * rows[k] + opened[k], "{dpi:?}: one opened");
            let w = l.wifi.unwrap();
            assert_eq!((w.button.w, w.button.h), buttons[k], "{dpi:?}: Connect");
            assert_eq!(wifi_row(&l, &w, 2).y, wifi_row(&l, &w, 1).y + opened[k], "{dpi:?}: under the opened one");
        }
        let l = layout(Dpi::P100, 0, 1, list(&three, Some(1)), i32::MAX);
        let w = l.wifi.unwrap();
        assert_eq!(part_at(&l, w.button.x + 2, w.button.y + 2), Some(Part::Connect));
        assert_eq!(part_at(&l, w.auto.x + 2, w.auto.y + 2), Some(Part::AutoConnect));
        assert_eq!(part_at(&l, 5, wifi_row(&l, &w, 2).y + 5), Some(Part::Wifi(2)));
        assert_eq!(part_at(&l, 5, w.top + 5), Some(Part::Adapter), "the adapter's entry");
        // The room: as many networks as fit, the opened one dropped with its row.
        let room = layout(Dpi::P100, 0, 1, list(&three[..2], None), i32::MAX).height;
        assert_eq!(layout(Dpi::P100, 0, 1, list(&three, None), room).wifi.unwrap().shown, 2);
        assert_eq!(layout(Dpi::P100, 0, 1, list(&three, Some(2)), room).wifi.unwrap().selected, None);
    }

    /// Folded, only the adapter's entry stays (the selection put away); the radio off, the entry
    /// and two lines, the second a link; folding hides them too.
    #[test]
    fn the_adapter_folds_its_list_away() {
        let three = [net("A", true), net("B", false), net("C", false)];
        let entries = [32, 41, 51, 60, 66];
        for (k, dpi) in DPIS.into_iter().enumerate() {
            let base = layout(dpi, 0, 1, None, i32::MAX).height;
            let folded = WifiList { networks: &three, selected: Some(1), folded: true, radio_off: false, denied: false };
            let l = layout(dpi, 0, 1, Some(folded), i32::MAX);
            let w = l.wifi.unwrap();
            assert_eq!((l.height, w.shown, w.selected, w.folded), (base + entries[k], 0, None, true), "{dpi:?}");
            assert_eq!(part_at(&l, 5, w.header.y + 2), Some(Part::Adapter));
            let off = WifiList { radio_off: true, ..WifiList::default() };
            let l = layout(dpi, 0, 1, Some(off), i32::MAX);
            let t = dpi.letters(false).height;
            let r = l.wifi.unwrap().turn_on.unwrap();
            assert_eq!(l.height, base + entries[k] + 2 * t + 2 * rp(k, 8) + rp(k, 4), "{dpi:?}: radio off");
            assert_eq!(part_at(&l, r.x + 2, r.y + 2), Some(Part::TurnOn));
            assert_eq!(layout(dpi, 0, 1, Some(WifiList { folded: true, ..off }), i32::MAX).height, base + entries[k]);
            // Location access denied: the same two lines, the second the link to Windows' list.
            let denied = layout(dpi, 0, 1, Some(WifiList { denied: true, ..WifiList::default() }), i32::MAX);
            let w = denied.wifi.unwrap();
            assert!(w.denied && w.turn_on.is_some() && denied.height == l.height, "{dpi:?}: denied");
        }
    }

    /// WlanMM.dll's bars: none at 0, then 1..=19 one, 20..=39 two, ..., 80..=100 five.
    #[test]
    fn signal_quality_makes_windows_7s_bars() {
        let got: Vec<u8> = [0, 1, 19, 20, 39, 40, 59, 60, 79, 80, 99, 100, 255].iter().map(|&q| bars(q)).collect();
        assert_eq!(got, [0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 5, 5]);
    }

    /// The highlight's stretch: its 3-pixel edges kept, the middle sampled at pixel centres; the
    /// picture's own size gives it back unchanged.
    #[test]
    fn theme_pictures_stretch_as_windows_7s() {
        assert!((0..74).all(|k| stretch_src(74, 74, k) == k));
        let rows: Vec<i32> = (0..20).map(|k| stretch_src(74, 20, k)).collect();
        assert_eq!(&rows[..4], &[0, 1, 2, 5]);
        assert_eq!(&rows[16..], &[68, 71, 72, 73]);
        assert!(rows.windows(2).all(|p| p[0] < p[1]));
        assert!((3..27).all(|k| stretch_src(7, 30, k) == 3), "one middle column, repeated");
    }
}
