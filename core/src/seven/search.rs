//! Windows 7's Start menu while it searches (measured 2026-12-10 on the Windows 7 VM at 96 DPI,
//! Aero; `docs/theme-spec.md`, "Windows 7's Start menu search"): what is typed stands in the search
//! box, and one white pane across the whole menu (the right column and the user tile gone, the
//! band and Shut down kept) lists the results in groups, each under its header ("Programs (21)"),
//! as many rows as the pane has room for, shared out in turn, then "See more results" above the
//! band.
//!
//! The rules (each measured): the groups in the order Programs, Control Panel, then the files'
//! kinds; rows dealt one to each group in turn, in that order, while the pane has room
//! (`allot`); the keys go through every header, row and "See more results" in turn, then back to
//! the box (`step`); the first row is chosen as results come.
//!
//! PROVISIONAL: past 100% every length is the 100% one times the scale (rounded down); the
//! header's letters are Segoe UI 15 px standing in for Windows' 16 (12 pt: not stored).

use super::menu::{self as sm, Geo, Pic};
use crate::art::Look;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Font;

/// A group of results, in Windows 7's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Programs,
    ControlPanel,
    /// PROVISIONAL: its place among the files' kinds (never seen on the VM).
    Documents,
    Music,
    Pictures,
    Videos,
    Files,
}

impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Kind::Programs => "Programs",
            Kind::ControlPanel => "Control Panel",
            Kind::Documents => "Documents",
            Kind::Music => "Music",
            Kind::Pictures => "Pictures",
            Kind::Videos => "Videos",
            Kind::Files => "Files",
        }
    }
}

/// One result: its name, its picture (the scale's small size) and what opens it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub name: String,
    pub icon: Option<Icon>,
    pub target: String,
}

/// A group: how many results it has in all (its header's count) and the first of them, as many as
/// could ever show (`MAX_HITS`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub kind: Kind,
    pub total: usize,
    pub hits: Vec<Hit>,
}

/// A group never shows more rows than this (a lone group at 100% shows 15).
pub const MAX_HITS: usize = 16;

/// The search as it stands: the text typed, the groups found so far (in `Kind` order), and whether
/// the part chosen was chosen by the pointer (603) rather than the keys (601).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Search {
    pub text: String,
    pub groups: Vec<Group>,
    pub pointer: bool,
}

impl Search {
    /// The groups of `kinds` replaced by `groups` (the others kept), in Windows' order; empty
    /// groups go.
    pub fn put(&mut self, kinds: &[Kind], groups: Vec<Group>) {
        self.groups.retain(|g| !kinds.contains(&g.kind));
        self.groups.extend(groups.into_iter().filter(|g| !g.hits.is_empty()));
        self.groups.sort_by_key(|g| g.kind);
    }
}

/// A part of the results the pointer and the keys can choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Header(usize),
    Row(usize, usize),
    More,
}

/// The results laid out: every spot with its box (header boxes are those the keys light), each
/// row's picture box, how many rows each group shows, and the clear button in the search box.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub spots: Vec<(Spot, Rect)>,
    pub icons: Vec<Rect>,
    pub shown: Vec<usize>,
    pub clear: Rect,
}

/// The lengths at 100% (`Geo::top` and the window's height aside), measured on the VM.
mod at100 {
    /// The first header's block starts this far down the menu (the pane's top is 9).
    pub const LIST_TOP: i32 = 15;
    /// A header's block (4 rows above its box, 1 below), its box, its line's row in the box, its
    /// letters' left and their capitals' top in the box.
    pub const HEADER: i32 = 32;
    pub const HEADER_BOX_DOWN: i32 = 4;
    pub const HEADER_BOX_X: i32 = 11;
    pub const HEADER_BOX_RIGHT: i32 = 11;
    pub const HEADER_BOX_H: i32 = 27;
    pub const HEADER_LINE: i32 = 13;
    pub const HEADER_TEXT_X: i32 = 18;
    pub const HEADER_CAPS: i32 = 7;
    /// The line runs from 6 after the header's letters (their advance in the stand-in 15 px
    /// letters: where the VM's lines start for "Programs (21)" and "Control Panel (246)") to 19
    /// short of the menu's right edge.
    pub const LINE_GAP: i32 = 6;
    pub const LINE_END: i32 = 19;
    /// A row: its box's left and its right inset, its pitch, its box's height (one more: a lit
    /// box covers the next row's top), its picture's place in it, its letters' left and capitals'
    /// top.
    pub const ROW_X: i32 = 25;
    pub const ROW_RIGHT: i32 = 15;
    pub const ROW: i32 = 21;
    pub const ROW_BOX: i32 = 22;
    pub const ROW_ICON: (i32, i32) = (4, 3);
    pub const ROW_TEXT_X: i32 = 24;
    pub const ROW_CAPS: i32 = 6;
    /// "See more results": its box (13 in from each side, 20 high, 25 above the band; the rows
    /// end 4 above it, as a header's block starts 4 above its box), its magnifier's place in it,
    /// its letters' left and capitals' top.
    pub const MORE_GAP: i32 = 4;
    pub const MORE_X: i32 = 13;
    pub const MORE_H: i32 = 20;
    pub const MORE_ABOVE_BAND: i32 = 25;
    pub const MORE_ICON_AT: (i32, i32) = (2, 1);
    pub const MORE_TEXT_X: i32 = 22;
    pub const MORE_CAPS: i32 = 5;
}

fn s(g: &Geo, v: i32) -> i32 {
    v * g.dpi.quarters() / 4
}

/// The letters' colours: a row's (black), a header's and "See more results"' (the darkest pixels
/// of their stems; the header's underline under the pointer is solid 1E3287), the header's line.
pub const ROW_TEXT: u32 = 0xFF00_0000;
pub const HEADER_TEXT: u32 = 0xFF1E_3287;
pub const MORE_TEXT: u32 = 0xFF02_1571;
pub const LINE: u32 = 0xFFE5_E5E5;
/// The typed text and the caret (black).
pub const BOX_TEXT: u32 = 0xFF00_0000;

pub const MORE: &str = "See more results";

const SELECTED: Pic = Pic::new(7, 74, crate::art::pic_exactly::<{ 7 * 74 * 4 }>("seven/menu-search-selected-601-pm", Look::Win7));
const PANE: Pic = Pic::new(27, 342, crate::art::pic_exactly::<{ 27 * 342 * 4 }>("seven/menu-search-pane-782-pm", Look::Win7));
const AERO_PANE: Pic = Pic::new(27, 342, crate::art::pic_exactly::<{ 27 * 342 * 4 }>("seven/menu-search-pane-812-pm", Look::Win7));
const BAND: Pic = Pic::new(46, 54, crate::art::pic_exactly::<{ 46 * 54 * 4 }>("seven/menu-search-band-784-pm", Look::Win7));
const AERO_BAND: Pic = Pic::new(46, 54, crate::art::pic_exactly::<{ 46 * 54 * 4 }>("seven/menu-search-band-814-pm", Look::Win7));
const CLEAR: Pic = Pic::new(15, 15, crate::art::pic_exactly::<{ 15 * 15 * 4 }>("seven/menu-search-clear-4", Look::Win7));
const MORE_ICON: Pic = Pic::new(16, 18, crate::art::pic_exactly::<{ 16 * 18 * 4 }>("seven/menu-search-more-pm", Look::Win7));

/// How many rows each group shows (`lens`: how many rows each could show) in a pane with `room`
/// rows for headers and rows: one row to each group in turn, in order, while the next fits
/// (Windows 7 on the VM: 21, 246, 4 and 9 results showed 3, 3, 3, 2; 3, 16, 1 showed 3, 9, 1).
/// Groups whose header does not fit with one row each show none.
pub fn allot(lens: &[usize], room: i32, header: i32, row: i32) -> Vec<usize> {
    let mut shown = vec![0; lens.len()];
    let mut groups = lens.iter().filter(|&&n| n > 0).count();
    while groups > 0 && groups as i32 * (header + row) > room {
        groups -= 1;
    }
    let live: Vec<usize> = (0..lens.len()).filter(|&i| lens[i] > 0).take(groups).collect();
    let mut left = (room - groups as i32 * header) / row.max(1);
    loop {
        let mut dealt = false;
        for &i in &live {
            if left > 0 && shown[i] < lens[i] {
                shown[i] += 1;
                left -= 1;
                dealt = true;
            }
        }
        if !dealt {
            return shown;
        }
    }
}

/// The search's results laid out in a window `h` rows high (the menu from `g.top`) at scale `g`.
pub fn layout(g: &Geo, h: i32, search: &Search) -> Layout {
    use at100::*;
    let band_top = h - g.band_h;
    let more = Rect::new(s(g, MORE_X), band_top - s(g, MORE_ABOVE_BAND), g.width - 2 * s(g, MORE_X), s(g, MORE_H));
    let top = g.top + s(g, LIST_TOP);
    let (header, row) = (s(g, HEADER), s(g, ROW));
    let lens: Vec<usize> = search.groups.iter().map(|gr| gr.hits.len().min(MAX_HITS)).collect();
    let shown = allot(&lens, more.y - s(g, MORE_GAP) - top, header, row);
    let mut out = Layout { shown: shown.clone(), ..Layout::default() };
    let mut y = top;
    for (k, &n) in shown.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let hx = s(g, HEADER_BOX_X);
        out.spots.push((Spot::Header(k), Rect::new(hx, y + s(g, HEADER_BOX_DOWN), g.width - hx - s(g, HEADER_BOX_RIGHT), s(g, HEADER_BOX_H))));
        y += header;
        for i in 0..n {
            let r = Rect::new(s(g, ROW_X), y, g.width - s(g, ROW_X) - s(g, ROW_RIGHT), s(g, ROW_BOX));
            out.icons.push(Rect::new(r.x + s(g, ROW_ICON.0), r.y + s(g, ROW_ICON.1), g.dpi.quarters() * 4, g.dpi.quarters() * 4));
            out.spots.push((Spot::Row(k, i), r));
            y += row;
        }
    }
    out.spots.push((Spot::More, more));
    // Where the magnifier stood (`menu::paint_search_box`: 20, 24, 29 in from the ring's right,
    // 5, 9, 14, 20, 27 below its top); PROVISIONAL past 100%: the 100% picture.
    let b = search_box(g, h);
    let at = |t: [i32; 5]| t[(g.dpi.quarters() - 4).clamp(0, 4) as usize];
    out.clear = Rect::new(b.x + b.w - at([20, 24, 29, 29, 29]), b.y - 1 + at([5, 9, 14, 20, 27]), CLEAR.w, CLEAR.h);
    out
}

/// The search box (its 1-pixel border), as `menu::layout` places it.
fn search_box(g: &Geo, h: i32) -> Rect {
    Rect::new(21, h - g.band_h + 12, g.pane_w - 28, g.box_h)
}

/// The spot the keys choose first: the first row (the first result).
pub fn first(l: &Layout) -> Option<usize> {
    l.spots.iter().position(|(s, _)| matches!(s, Spot::Row(..)))
}

/// What a spot stands for, kept when the results are dealt again (the files arriving move the
/// rows): a header by its group, a row by its group and target, "See more results".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chosen {
    Header(Kind),
    Row(Kind, String),
    More,
}

/// What spot `at` of `l` (laid out for `s`) stands for.
pub fn chosen(s: &Search, l: &Layout, at: usize) -> Option<Chosen> {
    Some(match l.spots.get(at)?.0 {
        Spot::Header(g) => Chosen::Header(s.groups.get(g)?.kind),
        Spot::Row(g, j) => {
            let group = s.groups.get(g)?;
            Chosen::Row(group.kind, group.hits.get(j)?.target.clone())
        }
        Spot::More => Chosen::More,
    })
}

/// The spot of `l` (laid out for `s`) that stands for `c`, if it is still there.
pub fn spot_of(s: &Search, l: &Layout, c: &Chosen) -> Option<usize> {
    (0..l.spots.len()).find(|&i| chosen(s, l, i).as_ref() == Some(c))
}

/// Up or Down from spot `at` (`None`: the box has the keys): every header, row and "See more
/// results" in turn, then the box, round again (Windows 7 on the VM).
pub fn step(l: &Layout, at: Option<usize>, down: bool) -> Option<usize> {
    let n = l.spots.len();
    match (at, down) {
        (None, true) => (n > 0).then_some(0),
        (None, false) => n.checked_sub(1),
        (Some(i), true) => (i + 1 < n).then_some(i + 1),
        (Some(i), false) => i.checked_sub(1),
    }
}

/// The spot whose box holds (x, y).
pub fn spot_at(l: &Layout, x: i32, y: i32) -> Option<usize> {
    l.spots.iter().position(|(_, r)| r.contains(x, y))
}

/// The theme's picture at (x, y) of a window `h` rows high while searching, as `menu::part_at`
/// (Basic's shape cut where a picture is not wholly opaque): the one pane (782, Aero's 812) across
/// the menu above the band; in the band, the left part 784 (814: 783's twin without the line
/// between the panes) as wide as the left pane, then its last column across to the pane's right
/// frame, which runs on down beside the band (the VM's capture: every opaque pixel of the band
/// equal; PROVISIONAL: the frame's last 9 rows, see-through there, are the band's).
pub fn part_at(g: &Geo, x: i32, y: i32, h: i32) -> u32 {
    if y < g.top {
        return 0;
    }
    let band_top = h - g.band_h;
    let a = g.aero;
    let (pane, band) = if a { (AERO_PANE, AERO_BAND) } else { (PANE, BAND) };
    let frame = 9;
    let p = if y < band_top || (x >= g.width - frame && y < h - frame) {
        let m = if a { (13, 13, 13, 0) } else { (13, 13, 11, 0) };
        let sy = if y < band_top { sm::row_t(y - g.top, band_top - g.top, pane.h, m.2, m.3, g.thick) } else { pane.h - 1 };
        pane.px(sm::col_t(x, g.width, pane.w, m.0, m.1, g.thick), sy)
    } else {
        let m = if a { (24, 21, 23, 29) } else { (23, 21, 23, 29) };
        let sx = if x < g.left_w { sm::col_t(x, g.left_w, band.w, m.0, m.1, g.thick) } else { band.w - 1 };
        band.px(sx, sm::row_t(y - band_top, g.band_h, band.h, m.2, m.3, g.thick))
    };
    if !a && p >> 24 < 255 { 0 } else { p }
}

/// `text` cut to `w` pixels with "..." at its end, as DT_END_ELLIPSIS.
fn ellipsized(font: &Font, text: &str, w: i32) -> String {
    if font.measure(text) <= w {
        return text.to_string();
    }
    let mut cut: String = text.to_string();
    while !cut.is_empty() && font.measure(&format!("{cut}...")) > w {
        cut.pop();
    }
    format!("{cut}...")
}

/// `text` with its capitals' top at row `caps`.
fn caps_at(fb: &mut Framebuffer, font: &Font, x: i32, caps: i32, text: &str, color: u32) -> i32 {
    let (top, _) = sm::capitals(font);
    font.draw(fb, x, caps - top, text, color)
}

/// The header's letters (Segoe UI 12 pt; PROVISIONAL: the stored size not above it).
pub fn header_font(g: &Geo) -> &'static Font {
    crate::text::segoe(4 * g.dpi.quarters(), false)
}

/// Paints the results over the pane (`part_at` already laid): the chosen spot `hot` (a row or "See
/// more results" chosen by the keys 601, by the pointer 603; a header chosen by the keys 603, under
/// the pointer only underlined),
/// the headers, rows and "See more results".
pub fn paint(fb: &mut Framebuffer, g: &Geo, search: &Search, l: &Layout, hot: Option<usize>) {
    use at100::*;
    let font = g.dpi.letters(false);
    let head = header_font(g);
    if let Some((spot, r)) = hot.and_then(|i| l.spots.get(i)) {
        // (a header under the pointer is only underlined)
        let pic = match spot {
            Spot::Header(_) if search.pointer => None,
            Spot::Row(..) | Spot::More if !search.pointer => Some(SELECTED),
            _ => Some(sm::LIST_HOT),
        };
        if let Some(pic) = pic {
            sm::nine(fb, pic, 0, *r, (3, 3, 3, 3), g.thick);
        }
    }
    let mut icons = l.icons.iter();
    for (k, (spot, r)) in l.spots.iter().enumerate() {
        match *spot {
            Spot::Header(i) => {
                let gr = &search.groups[i];
                let x = s(g, HEADER_TEXT_X);
                let caps = r.y + s(g, HEADER_CAPS);
                let title = format!("{} ({})", gr.kind.title(), gr.total);
                let end = x + caps_at(fb, head, x, caps, &title, HEADER_TEXT);
                if hot == Some(k) && search.pointer {
                    let (_, cap) = sm::capitals(head);
                    fb.hline(x - 1, caps + cap + 1, head.measure(gr.kind.title()), HEADER_TEXT);
                }
                let line_x = end + s(g, LINE_GAP);
                fb.hline(line_x, r.y + s(g, HEADER_LINE), g.width - s(g, LINE_END) - line_x + 1, LINE);
            }
            Spot::Row(i, j) => {
                let hit = &search.groups[i].hits[j];
                if let (Some(b), Some(icon)) = (icons.next(), &hit.icon) {
                    fb.draw_icon(icon, b.x + (b.w - icon.width) / 2, b.y + (b.h - icon.height) / 2);
                }
                let x = r.x + s(g, ROW_TEXT_X);
                let name = ellipsized(font, &hit.name, r.right() - 6 - x);
                caps_at(fb, font, x, r.y + s(g, ROW_CAPS), &name, ROW_TEXT);
            }
            Spot::More => {
                sm::at_size(fb, MORE_ICON, 0, r.x + s(g, MORE_ICON_AT.0), r.y + s(g, MORE_ICON_AT.1));
                caps_at(fb, font, r.x + s(g, MORE_TEXT_X), r.y + s(g, MORE_CAPS), MORE, MORE_TEXT);
            }
        }
    }
}

/// The typed text in the search box `b` (in place of the hint, at the hint's baseline `base_y`),
/// the caret after it, and the clear button where the magnifier stood.
/// A text longer than the box shows its end, as an edit box keeps its caret in sight.
pub fn paint_box(fb: &mut Framebuffer, g: &Geo, b: Rect, base_y: i32, text: &str, l: &Layout) {
    let font = g.dpi.letters(false);
    let x = b.x + 6 * g.dpi.quarters() / 4;
    let room = l.clear.x - x - 2;
    let mut shown = text;
    while font.measure(shown) > room && !shown.is_empty() {
        let next = shown.chars().next().map_or(0, char::len_utf8);
        shown = &shown[next..];
    }
    let end = x + font.draw(fb, x, base_y, shown, BOX_TEXT);
    fb.vline(end, b.y + 3 * g.dpi.quarters() / 4, b.h - 7 * g.dpi.quarters() / 4, BOX_TEXT);
    let c = l.clear;
    for y in 0..CLEAR.h {
        for x in 0..CLEAR.w {
            fb.set(c.x + x, c.y + y, CLEAR.px(x, y));
        }
    }
}

/// Control Panel's items Bevel95 finds (Windows 7's names; each opens its applet by its canonical
/// name, `control /name ...`, or Windows' own page where today's Windows has no applet).
/// PROVISIONAL: Windows 7 also lists each applet's tasks (246 items for "p").
pub const CONTROL_PANEL: &[(&str, &str)] = &[
    ("Action Center", "Microsoft.ActionCenter"),
    ("Administrative Tools", "Microsoft.AdministrativeTools"),
    ("AutoPlay", "Microsoft.AutoPlay"),
    ("Backup and Restore", "Microsoft.BackupAndRestore"),
    ("BitLocker Drive Encryption", "Microsoft.BitLockerDriveEncryption"),
    ("Color Management", "Microsoft.ColorManagement"),
    ("Credential Manager", "Microsoft.CredentialManager"),
    ("Date and Time", "Microsoft.DateAndTime"),
    ("Default Programs", "Microsoft.DefaultPrograms"),
    ("Device Manager", "Microsoft.DeviceManager"),
    ("Devices and Printers", "Microsoft.DevicesAndPrinters"),
    ("Display", "ms-settings:display"),
    ("Ease of Access Center", "Microsoft.EaseOfAccessCenter"),
    ("Folder Options", "Microsoft.FolderOptions"),
    ("Fonts", "Microsoft.Fonts"),
    ("Indexing Options", "Microsoft.IndexingOptions"),
    ("Internet Options", "Microsoft.InternetOptions"),
    ("Keyboard", "Microsoft.Keyboard"),
    ("Mouse", "Microsoft.Mouse"),
    ("Network and Sharing Center", "Microsoft.NetworkAndSharingCenter"),
    ("Notification Area Icons", "Microsoft.NotificationAreaIcons"),
    ("Personalization", "ms-settings:personalization"),
    ("Phone and Modem", "Microsoft.PhoneAndModem"),
    ("Power Options", "Microsoft.PowerOptions"),
    ("Programs and Features", "Microsoft.ProgramsAndFeatures"),
    ("Recovery", "Microsoft.Recovery"),
    ("Region and Language", "Microsoft.RegionAndLanguage"),
    ("RemoteApp and Desktop Connections", "Microsoft.RemoteAppAndDesktopConnections"),
    ("Sound", "Microsoft.Sound"),
    ("Speech Recognition", "Microsoft.SpeechRecognition"),
    ("Sync Center", "Microsoft.SyncCenter"),
    ("System", "Microsoft.System"),
    ("Taskbar and Start Menu", "ms-settings:taskbar"),
    ("Troubleshooting", "Microsoft.Troubleshooting"),
    ("User Accounts", "Microsoft.UserAccounts"),
    ("Windows Defender", "windowsdefender:"),
    ("Windows Firewall", "Microsoft.WindowsFirewall"),
    ("Windows Update", "ms-settings:windowsupdate"),
];

/// Whether a word of `name` begins with `text` (case aside; Windows 7's way: "p" finds "Windows
/// PowerShell" and "Command Prompt").
pub fn begins_word(name: &str, text: &str) -> bool {
    let (name, text) = (crate::text::fold(name), crate::text::fold(text.trim()));
    !text.is_empty() && (name.starts_with(&text) || crate::find::a_word_begins(&name, &text))
}

/// Control Panel's items `text` finds: those a word of whose name it begins, the names beginning
/// with it first, A to Z within (PROVISIONAL: Windows 7's own order is its own).
pub fn control_panel(text: &str) -> Vec<(&'static str, &'static str)> {
    let t = crate::text::fold(text.trim());
    let mut found: Vec<(bool, &str, &str)> =
        CONTROL_PANEL.iter().filter(|(n, _)| begins_word(n, text)).map(|&(n, c)| (!crate::text::fold(n).starts_with(&t), n, c)).collect();
    found.sort();
    found.into_iter().map(|(_, n, c)| (n, c)).collect()
}

/// The files' group of a file found (by its name's ending; a folder, or a file of no known kind,
/// by the library folder it is in, `libraries`; else Files).
pub fn kind_of(path: &str, folder: bool, libraries: &[(Kind, String)]) -> Kind {
    let lower = path.to_lowercase();
    let ext = lower.rsplit_once('.').map(|(_, e)| e).filter(|e| !e.contains('\\')).unwrap_or("");
    let by_ext = match ext {
        _ if folder => None,
        "mp3" | "wma" | "wav" | "m4a" | "flac" | "aac" | "ogg" | "mid" | "midi" => Some(Kind::Music),
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tif" | "tiff" | "heic" | "webp" | "ico" => Some(Kind::Pictures),
        "mp4" | "wmv" | "avi" | "mkv" | "mov" | "m4v" | "mpg" | "mpeg" => Some(Kind::Videos),
        "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "pdf" | "txt" | "rtf" | "odt" | "ods" | "odp" | "csv" | "md" => Some(Kind::Documents),
        _ => None,
    };
    by_ext.or_else(|| libraries.iter().find(|(_, dir)| lower.starts_with(&format!("{}\\", dir.to_lowercase()))).map(|(k, _)| *k)).unwrap_or(Kind::Files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seven::Dpi;

    fn group(kind: Kind, n: usize) -> Group {
        Group { kind, total: n, hits: (0..n.min(MAX_HITS)).map(|i| Hit { name: format!("{kind:?} {i}"), icon: None, target: String::new() }).collect() }
    }

    /// Windows 7's deal of rows (the VM's captures at 100%: the pane holds 11 rows with four
    /// groups, 13 with three, 16 with one).
    #[test]
    fn rows_are_dealt_in_turn_as_windows_7s() {
        let g = Geo::of(Dpi::P100);
        let mut search = Search::default();
        type Case<'a> = (&'a [(Kind, usize)], &'a [usize]);
        let cases: [Case; 4] = [
            (&[(Kind::Programs, 21), (Kind::ControlPanel, 246), (Kind::Music, 4), (Kind::Pictures, 9)], &[3, 3, 3, 2]),
            (&[(Kind::Programs, 3), (Kind::ControlPanel, 16), (Kind::Files, 1)], &[3, 9, 1]),
            (&[(Kind::ControlPanel, 1), (Kind::Music, 4), (Kind::Pictures, 8), (Kind::Videos, 2)], &[1, 4, 4, 2]),
            (&[(Kind::ControlPanel, 6)], &[6]),
        ];
        for (groups, want) in cases {
            search.groups = groups.iter().map(|&(k, n)| group(k, n)).collect();
            assert_eq!(layout(&g, sm::MEASURED_H, &search).shown, want, "{groups:?}");
        }
        search.groups = vec![group(Kind::ControlPanel, 40)];
        assert_eq!(layout(&g, sm::MEASURED_H, &search).shown, [16]);
        assert_eq!(allot(&[5, 5, 5], 52, 32, 21), [0, 0, 0], "no room for a header and a row");
        assert_eq!(allot(&[5, 5, 5], 106, 32, 21), [1, 1, 0]);
    }

    /// The places measured on the VM at 100% (menu coordinates, the menu's top at 0): the first
    /// header's box at 11, 19 (389 x 27), its first row at 25, 47 (371 x 22), the rows 21 apart,
    /// the next header's box 4 rows after the last row's pitch, "See more results" at 13, 397
    /// (385 x 20).
    #[test]
    fn the_results_stand_where_windows_7_put_them() {
        let g = Geo::of(Dpi::P100);
        let search = Search { groups: vec![group(Kind::Programs, 21), group(Kind::ControlPanel, 3)], ..Search::default() };
        let l = layout(&g, sm::MEASURED_H, &search);
        assert_eq!(l.spots[0], (Spot::Header(0), Rect::new(11, 19, 389, 27)));
        assert_eq!(l.spots[1], (Spot::Row(0, 0), Rect::new(25, 47, 371, 22)));
        assert_eq!(l.icons[0], Rect::new(29, 50, 16, 16));
        let next = l.spots.iter().position(|(s, _)| *s == Spot::Header(1)).unwrap();
        let last_row = l.spots[next - 1].1;
        assert_eq!(l.spots[2].1.y - l.spots[1].1.y, 21);
        assert_eq!(l.spots[next].1.y, last_row.y + 21 + 4);
        assert_eq!(*l.spots.last().unwrap(), (Spot::More, Rect::new(13, 397, 385, 20)));
        assert_eq!(l.clear, Rect::new(223, 438, 15, 15));
    }

    /// The keys: the first row first; Down through rows, the next header, its rows, "See more
    /// results", then the box, then the first header (the VM: "ab", Down six times).
    #[test]
    fn the_keys_go_round_as_windows_7s() {
        let g = Geo::of(Dpi::P100);
        let search = Search { groups: vec![group(Kind::Programs, 2), group(Kind::ControlPanel, 1)], ..Search::default() };
        let l = layout(&g, sm::MEASURED_H, &search);
        let mut at = first(&l);
        let mut seen = Vec::new();
        for _ in 0..7 {
            seen.push(at.map(|i| l.spots[i].0));
            at = step(&l, at, true);
        }
        use Spot::*;
        assert_eq!(seen, [Some(Row(0, 0)), Some(Row(0, 1)), Some(Header(1)), Some(Row(1, 0)), Some(More), None, Some(Header(0))]);
        assert_eq!(step(&l, Some(0), false), None, "Up from the first header: the box");
        assert_eq!(step(&l, None, false), Some(l.spots.len() - 1));
        assert_eq!(spot_at(&l, 30, 50), Some(1));
    }

    #[test]
    fn words_are_found_from_their_start() {
        assert!(begins_word("Windows PowerShell", "p") && begins_word("Command Prompt", "P"));
        assert!(!begins_word("Snipping Tool", "p") && !begins_word("Paint", " "));
        assert_eq!(control_panel("de").first(), Some(&("Default Programs", "Microsoft.DefaultPrograms")));
        assert!(control_panel("de").iter().any(|(n, _)| *n == "RemoteApp and Desktop Connections"));
        let libs = vec![(Kind::Music, "C:\\Users\\Me\\Music".to_string())];
        assert_eq!(kind_of("C:\\Users\\Me\\Music\\Sample Music", true, &libs), Kind::Music);
        assert_eq!(kind_of("C:\\Users\\Me\\Desktop", true, &libs), Kind::Files);
        assert_eq!(kind_of("C:\\x\\a.JPG", false, &libs), Kind::Pictures);
        assert_eq!(kind_of("C:\\x.y\\readme", false, &libs), Kind::Files);
        let mut s = Search::default();
        s.put(&[Kind::Music], vec![group(Kind::Music, 2)]);
        s.put(&[Kind::Programs, Kind::ControlPanel], vec![group(Kind::Programs, 1), group(Kind::ControlPanel, 0)]);
        assert_eq!(s.groups.iter().map(|g| g.kind).collect::<Vec<_>>(), [Kind::Programs, Kind::Music]);
    }
}
