//! Bitmap-font text. A `Font` is one small 1-bit picture per character; the letters the programs
//! draw with are stored in the program (`stored`, since 0.1.5: made once from Windows' own fonts
//! by bevel-winkit's tests, never asked of Windows at run time). Everything else (drawing,
//! measuring, "..." eliding) happens here, so it is identical on every platform.
//!
//! A `Font` can also be saved as a plain-text "fixture" (ASCII art, see `to_text`), which
//! is how the headless tests get real Windows glyphs without calling Windows.

use std::fmt::Write as _;
use std::sync::LazyLock;

use crate::fb::Framebuffer;

pub mod extra;

/// The fixed MS Sans Serif face used by classic dialog templates and HTML Help controls,
/// even when the system caption font is Tahoma: the stored letters (`stored`), with every
/// alphabet's, in the programs and the headless tests alike.
pub(crate) fn ms_sans_serif() -> &'static Font {
    static FONT: LazyLock<Font> = LazyLock::new(|| stored("MS Sans Serif", 11, false).expect("the stored MS Sans Serif letters"));
    &FONT
}

/// Its bold (XP's Solitaire's status line, `solitaire::chrome`).
pub(crate) fn ms_sans_serif_bold() -> &'static Font {
    static FONT: LazyLock<Font> = LazyLock::new(|| stored("MS Sans Serif", 11, true).expect("the stored MS Sans Serif letters"));
    &FONT
}

/// The letters the programs draw with, stored as pixels (brief 89, 0.1.5: no program asks Windows
/// for a font any more, so that step can never fail on anyone's PC): every face, size and weight
/// Bevel95 uses, each with the letters of code page 1252 and of the other alphabets
/// (`bevel_winkit::font::gdi::charset`), as Windows 11's own fonts draw them at 96 DPI without
/// smoothing (made again by `cargo regen-letters`, and checked letter for letter against Windows
/// on the PC, by `bevel_winkit::font::gdi`'s tests). Kept in bevel-art (`art/assets/fonts`).
const STORED: [(&str, i32, bool, crate::art::Pic); 19] = [
    // Windows 3.1's System font (2026-12-10): VGASYS.FON's one font, 16 pixels, bold by its own
    // drawing, code page 1252's 224 letters only (`core::win31`).
    ("System", 16, false, crate::art::pic("letters/system-16px", crate::art::ANY)),
    // Notepad's letters in the 95 and 98 looks (2026-12-01): Fixedsys 8 x 15 from Windows' own
    // vgafix.fon, code page 1252's 224 letters only (`core::notepad::fixedsys`).
    ("Fixedsys", 15, false, crate::art::pic("letters/fixedsys-15px", crate::art::ANY)),
    // Notepad's letters in the 2000 look and under XP (2026-12-03): Lucida Console 10 pt, 8 x 13
    // cells (`core::notepad::lucida_console`).
    ("Lucida Console", 13, false, crate::art::pic("letters/lucida-console-13px", crate::art::ANY)),
    // The Windows 7 style's letters at its larger scales (brief 118; `seven::Dpi::letters_px`).
    ("Tahoma", 13, false, crate::art::pic("letters/tahoma-13px", crate::art::ANY)),
    ("Tahoma", 15, false, crate::art::pic("letters/tahoma-15px", crate::art::ANY)),
    ("Tahoma", 17, false, crate::art::pic("letters/tahoma-17px", crate::art::ANY)),
    ("Tahoma", 19, false, crate::art::pic("letters/tahoma-19px", crate::art::ANY)),
    ("Tahoma", 21, false, crate::art::pic("letters/tahoma-21px", crate::art::ANY)),
    ("Tahoma", 23, false, crate::art::pic("letters/tahoma-23px", crate::art::ANY)),
    ("Tahoma", 25, false, crate::art::pic("letters/tahoma-25px", crate::art::ANY)),
    ("MS Sans Serif", 11, false, crate::art::pic("letters/ms-sans-serif-11px", crate::art::ANY)),
    ("MS Sans Serif", 11, true, crate::art::pic("letters/ms-sans-serif-11px-bold", crate::art::ANY)),
    // Hearts' names on the table and its Pass button (MSHEARTS.EXE's own string table asks for MS
    // Sans Serif 13, bold): the 10pt letters of SSERIFE.FON.
    ("MS Sans Serif", 13, true, crate::art::pic("letters/ms-sans-serif-13px-bold", crate::art::ANY)),
    ("Tahoma", 11, false, crate::art::pic("letters/tahoma-11px", crate::art::ANY)),
    ("Tahoma", 11, true, crate::art::pic("letters/tahoma-11px-bold", crate::art::ANY)),
    ("Tahoma", 17, true, crate::art::pic("letters/tahoma-17px-bold", crate::art::ANY)),
    ("Verdana", 11, false, crate::art::pic("letters/verdana-11px", crate::art::ANY)),
    ("Verdana", 11, true, crate::art::pic("letters/verdana-11px-bold", crate::art::ANY)),
    ("Verdana", 21, true, crate::art::pic("letters/verdana-21px-bold", crate::art::ANY)),
];

/// The share of the colour (of 255) Windows 7 lays a ClearType pixel onto glass with, by its red,
/// green and blue levels (0..=6 each) as `r + 2g + b` (`Font::draw_composited`): measured on an
/// Aero preview's title at 175 and 200% (2026-12-09). 13 and 15 were never seen: between their
/// neighbours (PROVISIONAL).
const COMPOSITED: [u8; 25] =
    [0, 18, 39, 56, 72, 86, 101, 114, 127, 138, 149, 159, 170, 177, 184, 193, 202, 205, 212, 219, 224, 230, 240, 245, 255];

/// Windows 7's own letters (brief 120): Segoe UI 9 pt with ClearType at 100, 125, 150, 175 and
/// 200% (12, 15, 18, 21, 24 px), drawn by the owner's Windows 7 Reference PC itself and stored with
/// their coverage levels (`Font::new_smooth`; made by `core/tests/seven_letters.rs`), and the
/// italic of the search box's hint (printable ASCII only).
const STORED_CLEARTYPE: [(i32, bool, crate::art::Pic); 10] = [
    (12, false, crate::art::pic("letters/segoe-ui-12px-cleartype", crate::art::ANY)),
    (15, false, crate::art::pic("letters/segoe-ui-15px-cleartype", crate::art::ANY)),
    (18, false, crate::art::pic("letters/segoe-ui-18px-cleartype", crate::art::ANY)),
    (21, false, crate::art::pic("letters/segoe-ui-21px-cleartype", crate::art::ANY)),
    (24, false, crate::art::pic("letters/segoe-ui-24px-cleartype", crate::art::ANY)),
    (12, true, crate::art::pic("letters/segoe-ui-italic-12px-cleartype", crate::art::ANY)),
    (15, true, crate::art::pic("letters/segoe-ui-italic-15px-cleartype", crate::art::ANY)),
    (18, true, crate::art::pic("letters/segoe-ui-italic-18px-cleartype", crate::art::ANY)),
    (21, true, crate::art::pic("letters/segoe-ui-italic-21px-cleartype", crate::art::ANY)),
    (24, true, crate::art::pic("letters/segoe-ui-italic-24px-cleartype", crate::art::ANY)),
];

/// Windows 7's Segoe UI with ClearType at `px` (12, 15, 18, 21 or 24; a size between or beyond
/// takes the nearest lower one, PROVISIONAL), regular or the italic, read once and kept.
pub fn segoe(px: i32, italic: bool) -> &'static Font {
    static READ: [std::sync::OnceLock<Font>; 10] = [const { std::sync::OnceLock::new() }; 10];
    let k = STORED_CLEARTYPE.iter().rposition(|&(p, it, _)| it == italic && p <= px.max(12)).expect("12 px is stored");
    READ[k].get_or_init(|| {
        let (_, italic, bytes) = STORED_CLEARTYPE[k];
        match Font::from_stored_smooth(&bytes, if italic { "Segoe UI Italic" } else { "Segoe UI" }) {
            Ok(font) => Font { em: EmPx(STORED_CLEARTYPE[k].0), ..font },
            Err(e) => panic!("Bevel95's built-in letters cannot be read (a mistake in the program): {e}"),
        }
    })
}

const STORED_BOLD: [(i32, crate::art::Pic); 5] = [
    (12, crate::art::pic("letters/segoe-ui-bold-12px-cleartype", crate::art::ANY)),
    (15, crate::art::pic("letters/segoe-ui-bold-15px-cleartype", crate::art::ANY)),
    (18, crate::art::pic("letters/segoe-ui-bold-18px-cleartype", crate::art::ANY)),
    (21, crate::art::pic("letters/segoe-ui-bold-21px-cleartype", crate::art::ANY)),
    (24, crate::art::pic("letters/segoe-ui-bold-24px-cleartype", crate::art::ANY)),
];

/// Windows 7's Segoe UI Bold with ClearType at `px` (as `segoe`: 12..24, the nearest lower size),
/// printable ASCII only: drawn by the contributor's Windows 7 VM itself (GDI, CreateFont weight 700, white on
/// black; 2026-12-09) and stored with their coverage levels as the regular ones.
pub fn segoe_bold(px: i32) -> &'static Font {
    static READ: [std::sync::OnceLock<Font>; 5] = [const { std::sync::OnceLock::new() }; 5];
    let k = STORED_BOLD.iter().rposition(|&(p, _)| p <= px.max(12)).expect("12 px is stored");
    READ[k].get_or_init(|| match Font::from_stored_smooth(&STORED_BOLD[k].1, "Segoe UI Bold") {
        Ok(font) => font,
        Err(e) => panic!("Bevel95's built-in letters cannot be read (a mistake in the program): {e}"),
    })
}

/// Windows 7's caption letters: Segoe UI 9 pt with ClearType as the contributor's Windows 7 VM's GDI draws it
/// (black on white; 2026-12-10), the caption title's advances measured on the contributor's VM's sheet.
pub fn segoe_caption() -> &'static Font {
    static READ: std::sync::OnceLock<Font> = std::sync::OnceLock::new();
    READ.get_or_init(|| {
        const BYTES: crate::art::Pic = crate::art::pic("letters/segoe-ui-12px-gdi-cleartype", crate::art::ANY);
        match Font::from_stored_smooth(&BYTES, "Segoe UI") {
            Ok(font) => font,
            Err(e) => panic!("Bevel95's built-in letters cannot be read (a mistake in the program): {e}"),
        }
    })
}

/// Windows 7's dialog letters: Tahoma 8 pt (11 px) with ClearType, as the contributor's Windows 7 VM's GDI draws
/// MS Shell Dlg 2 (black on white; 2026-12-10), regular or bold; their advances are
/// the aliased Tahoma 11's, so a layout made with one holds with the other.
pub fn tahoma_cleartype(bold: bool) -> &'static Font {
    static READ: [std::sync::OnceLock<Font>; 2] = [const { std::sync::OnceLock::new() }; 2];
    READ[usize::from(bold)].get_or_init(|| {
        const REGULAR: crate::art::Pic = crate::art::pic("letters/tahoma-11px-cleartype", crate::art::ANY);
        const BOLD: crate::art::Pic = crate::art::pic("letters/tahoma-11px-bold-cleartype", crate::art::ANY);
        let (bytes, name) = if bold { (BOLD, "Tahoma Bold") } else { (REGULAR, "Tahoma") };
        match Font::from_stored_smooth(&bytes, name) {
            Ok(font) => Font { dialog: true, ..font },
            Err(e) => panic!("Bevel95's built-in letters cannot be read (a mistake in the program): {e}"),
        }
    })
}

/// Windows XP's caption letters (Luna's title bars, XP folder windows): Trebuchet MS bold 10 pt (13 px)
/// with XP's "Standard" smoothing, as GDI draws them from the owner's XP's own trebucbd.ttf
/// (bevel-winkit's `font::gdi::tests::regenerate_xp_caption_letters`), read once and kept.
pub fn xp_caption() -> &'static Font {
    static FONT: LazyLock<Font> = LazyLock::new(|| match Font::from_stored_gray(&XP_CAPTION, "Trebuchet MS", true) {
        Ok(font) => Font { em: EmPx(13), ..font },
        Err(e) => panic!("Bevel95's built-in letters cannot be read (a mistake in the program): {e}"),
    });
    &FONT
}

/// Windows XP's Start menu name letters (Luna's StartPanel.UserPane font): Franklin Gothic Medium
/// 14 pt (19 px) with XP's "Standard" smoothing, as the XP Reference PC itself drew them, every
/// character of the stored set (`core/tests/xp_name.rs`, `regenerate_xp_name_letters_from_the_pc`),
/// read once and kept.
pub fn xp_user_name() -> &'static Font {
    static FONT: LazyLock<Font> = LazyLock::new(|| match Font::from_stored_gray(&XP_USER_NAME, "Franklin Gothic Medium", false) {
        Ok(font) => Font { em: EmPx(19), ..font },
        Err(e) => panic!("Bevel95's built-in letters cannot be read (a mistake in the program): {e}"),
    });
    &FONT
}

/// The stored form of `xp_user_name`.
pub const XP_USER_NAME: crate::art_file::Pic = crate::art::pic("letters/franklin-gothic-medium-19px-smooth", crate::art::ANY);
/// How smoothed letters darken (`Font::draw_gray`): a channel where the letters are darker than
/// what lies under them takes a far smaller share than one where they are lighter (GDI's smoothing
/// is not linear: the stored shares are its white on black). Measured on the owner's XP: the
/// caption's 0A1883 shadow over the blue, each share's green and blue fitted (`core/tests/xp_frame.rs`).
const DARKER: [(u8, u8); 15] = [
    (104, 14), (124, 20), (140, 30), (154, 37), (167, 45), (178, 56), (189, 65), (199, 76),
    (208, 87), (217, 99), (225, 113), (233, 131), (240, 150), (248, 177), (255, 255),
];

fn darker(share: u8) -> u8 {
    DARKER.iter().find(|&&(s, _)| s >= share).map_or(255, |&(s, d)| if s == share { d } else { (u32::from(d) * u32::from(share) / u32::from(s)) as u8 })
}

/// The stored form of `xp_caption`.
pub const XP_CAPTION: crate::art_file::Pic = crate::art::pic("letters/trebuchet-ms-13px-bold-smooth", crate::art::ANY);

/// Every stored face, size and weight (for the checks and for making them again).
pub fn stored_list() -> impl Iterator<Item = (&'static str, i32, bool)> {
    STORED.iter().map(|&(face, px, bold, _)| (face, px, bold))
}

/// The stored letters of `face` at `px` pixels per em, regular or bold (`None`: Bevel95 stores no
/// such font). Built-in letters that cannot be read are a mistake in the program, never something
/// of the PC's (`every_stored_font_reads` proves they all read): it stops with the reason, not in
/// silence (the review of brief 89).
pub fn stored(face: &str, px: i32, bold: bool) -> Option<Font> {
    let &(name, px, _, bytes) = STORED.iter().find(|&&(f, p, b, _)| f.eq_ignore_ascii_case(face) && p == px && b == bold)?;
    match Font::from_stored(&bytes, name, bold) {
        Ok(font) => Some(Font { em: EmPx(px), ..font }),
        Err(e) => panic!("Bevel95's built-in letters cannot be read (a mistake in the program): {e}"),
    }
}

/// One character: how far it moves the pen, and its ink.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub ch: char,
    /// Pen movement in pixels (GDI's text extent for this character).
    pub advance: i32,
    /// Left edge of the ink relative to the pen (can be negative).
    pub ink_x: i32,
    /// Width of the ink; 0 for blank characters like space.
    pub ink_w: i32,
    /// `ink_w` × font height booleans, row by row, from the top of the font's cell.
    pub ink: Vec<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Font {
    pub name: String,
    pub bold: bool,
    /// Cell height (GDI `tmHeight`).
    pub height: i32,
    /// Cell top to baseline (GDI `tmAscent`).
    pub ascent: i32,
    /// Extra width Windows adds to a string of a bold it makes up itself (GDI `tmOverhang`:
    /// 1 for bold MS Sans Serif, which has no bold of its own). It shows in access-key
    /// underlines, which are that much longer ("&Close" in Windows 95's window menu), and in
    /// a menu whose widest entry is bold (Windows 95's speaker menu), which is that much wider.
    pub overhang: i32,
    /// Sorted by character.
    glyphs: Vec<Glyph>,
    /// ClearType letters (brief 120, Windows 7's Segoe UI): per glyph, in `glyphs`' order, the
    /// coverage level (0..=6, sixths) of red, green and blue for each pixel of its ink box
    /// (`ink_w` × height × 3); empty for the plain letters of the classic looks.
    levels: Vec<Vec<u8>>,
    /// Smoothed letters (Windows XP's "Standard" font smoothing, XP folder windows: its title bars): per
    /// glyph, in `glyphs`' order, its ink box's share of ink, 0..=255, per pixel row by row
    /// (`ink_w` × height); empty for every other font.
    gray: Vec<Vec<u8>>,
    /// The pixels per em the letters were drawn at (the stored faces' size; 0 where not known, then
    /// taken from the cell): what a character the font lacks is fetched beside (`extra`).
    em: EmPx,
    /// Windows 7's dialog letters as its DrawText lays them (measured on the contributor's VM's Taskbar and Start
    /// Menu Properties): nothing left of where the text starts (clipped to the text's rectangle,
    /// so the first letter's ClearType edge left of it is not drawn), and where two letters' boxes
    /// meet their levels add up (to 6) rather than the larger one being kept.
    dialog: bool,
}

/// A font's pixels per em. Not part of the letters' equality: two fonts with the same letters are
/// the same letters (the stored form keeps no em; the round trips compare letters).
#[derive(Clone, Copy, Debug, Default)]
struct EmPx(i32);

impl PartialEq for EmPx {
    fn eq(&self, _: &EmPx) -> bool {
        true
    }
}

impl Eq for EmPx {}

/// Which glyph `Font::glyph` chose for a character.
enum Pick {
    /// One of the font's own (`glyphs[i]`).
    Own(usize),
    /// Fetched from today's Windows (`extra`), held while it is used.
    Extra(std::sync::Arc<extra::Extra>),
    /// An invisible mark: nothing.
    Nothing,
}

/// A glyph as `Font::glyph` gives it: one of the font's own, or a fetched one held for as long as
/// this is (the store may let go of it meanwhile). Reads as a `Glyph` (`Deref`).
#[derive(Clone)]
pub enum GlyphRef<'a> {
    Own(&'a Glyph),
    Fetched(std::sync::Arc<extra::Extra>),
}

impl std::ops::Deref for GlyphRef<'_> {
    type Target = Glyph;
    fn deref(&self) -> &Glyph {
        match self {
            GlyphRef::Own(g) => g,
            GlyphRef::Fetched(e) => &e.glyph,
        }
    }
}

impl PartialEq for GlyphRef<'_> {
    fn eq(&self, other: &GlyphRef<'_>) -> bool {
        **self == **other
    }
}

impl PartialEq<&Glyph> for GlyphRef<'_> {
    fn eq(&self, other: &&Glyph) -> bool {
        **self == **other
    }
}

impl std::fmt::Debug for GlyphRef<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (**self).fmt(f)
    }
}

/// The regular and bold faces of one era's UI font.
#[derive(Clone, Copy, Debug)]
pub struct Fonts<'a> {
    pub regular: &'a Font,
    pub bold: &'a Font,
}

const MAGIC: &str = "bevel95-font 1";

/// Shown in place of characters the font does not have and that have no stand-in
/// (`stand_in`): what Windows 95 did too.
const FALLBACK: char = '?';

/// What an invisible mark the font lacks draws: nothing, 0 wide.
static NOTHING: Glyph = Glyph { ch: '\u{200B}', advance: 0, ink_x: 0, ink_w: 0, ink: Vec::new() };

/// Marks that only steer how text is laid out (zero-width spaces and joiners, direction marks
/// and embeddings, the word joiner and invisible operators, variation selectors, the byte
/// order mark): Bevel95's own rule draws them as nothing. Windows 95 showed most as "?".
fn invisible(ch: char) -> bool {
    matches!(
        ch,
        '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
    )
}

/// The character drawn for `ch` when the font lacks it: for a round dot (U+25CF black circle,
/// which some editors put before the title of an unsaved file, U+2B24 and U+26AB), the bullet
/// U+2022 (Bevel95's own rule; Windows' best fit has "?" for them); else Windows' own best fit
/// to code page 1252 (`best_fit`, what Windows 95 read titles through: U+0141 as "L").
fn stand_in(ch: char) -> Option<char> {
    match ch {
        '\u{25CF}' | '\u{2B24}' | '\u{26AB}' => Some('\u{2022}'),
        _ => crate::best_fit::best_fit(ch),
    }
}

/// Glyph rows that today's fonts draw differently from the Windows a look comes from, as
/// (font, bold, character, row, pixels). Today's Tahoma bends the tail of "y" one row lower
/// than Windows 2000's did ("Accessibility", "System Tools" in GUIdebook's screenshots).
/// The bold "x" in Windows 2000's Internet Explorer caption has two separate strokes on row 6.
const PERIOD_GLYPHS: &[(&str, bool, char, usize, &str)] = &[
    ("Tahoma", false, 'y', 11, ".#..."),
    ("Tahoma", true, 'x', 6, "##..##"),
    // The web view's title in Windows 98 (Verdana 16pt bold, win98-truecolor-web-v1-none): the
    // two strokes of "v" meet a row later.
    ("Verdana", true, 'v', 12, ".#####..#####."),
    // ... and its text (Verdana 8pt, the dates of -web-v1-file): "/" steps two rows at a time.
    ("Verdana", false, '/', 3, "....#"),
];

/// Glyphs of the bold font of Explorer's menus in Windows 2000 (the bold Open of every desktop
/// icon's menu, `private/reference/refs/vm/win2000-truecolor-item-menu-*`) that differ from today's Tahoma Bold:
/// a round "O" a pixel wider and an "e" whose bowl closes at the bottom right. Windows 2000's
/// own window menus and titles match today's Tahoma Bold (their compare-refs cases), so only
/// menus marked `Menu::explorer_bold` use these. As (character, wider by, rows from the glyph's
/// first inked row).
const EXPLORER_BOLD_SHAPES: &[(char, i32, &[&str])] = &[
    ('O', 1, &["..####..", ".##..##.", "##....##", "##....##", "##....##", "##....##", ".##..##.", "..####.."]),
    ('e', 0, &[".####.", "##..##", "######", "##....", "##..##", ".####."]),
];

/// A menu label without its access-key marker, and which character (by index) the marker
/// was on: "Sh&ut Down..." gives ("Shut Down...", Some(2)). "&&" stands for a plain "&".
pub fn split_access_key(label: &str) -> (String, Option<usize>) {
    let mut text = String::with_capacity(label.len());
    let mut key = None;
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => text.push('&'),
                Some(next) => {
                    key.get_or_insert(text.chars().count());
                    text.push(next);
                }
                None => {}
            }
        } else {
            text.push(c);
        }
    }
    (text, key)
}

/// `text` with case taken out, for finding what a person types: lowercase, letter by letter, in
/// every alphabet the atlases hold (Cyrillic, Greek, Central European, Turkish, Baltic as well
/// as Latin), with the three letters whose lowercase is not one plain letter made so: Turkish
/// capital I with dot and dotless i are both "i" (so "istanbul" finds "İstanbul", and typing on
/// a keyboard of either kind finds both), and Greek final sigma is sigma (a word typed in
/// capitals, then continued, still finds it). One character in, one character out.
pub fn fold(text: &str) -> String {
    text.chars().map(fold_char).collect()
}

/// `fold` of one character (a search can fold as it goes, without a folded copy of the text).
pub fn fold_char(c: char) -> char {
    match c {
        '\u{0130}' | '\u{0131}' => 'i',
        '\u{03C2}' => '\u{03C3}',
        c => {
            let mut lower = c.to_lowercase();
            match (lower.next(), lower.next()) {
                (Some(l), None) => l,
                _ => c,
            }
        }
    }
}

/// Whether two names are the same name to Windows' file system, case aside: letter by letter,
/// each letter's uppercase where it is one letter (as Windows' own table has it: "Файл" and
/// "ФАЙЛ" are one name, "straße" and "STRASSE" are not).
pub fn same_name(a: &str, b: &str) -> bool {
    let upper = |c: char| {
        let mut u = c.to_uppercase();
        match (u.next(), u.next()) {
            (Some(u), None) => u,
            _ => c,
        }
    };
    a.chars().map(upper).eq(b.chars().map(upper))
}

/// A word (text without spaces) cut where a line may break inside it: between East Asian
/// characters (`extra::break_before`; Chinese and Japanese names have no spaces). A word of other
/// letters comes back whole, so wrapping by `split(' ')` and then by these pieces breaks Western
/// text exactly as before.
pub fn pieces(word: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut before: Option<char> = None;
    for (i, ch) in word.char_indices() {
        if before.is_some_and(|b| extra::break_before(b, ch)) {
            out.push(&word[start..i]);
            start = i;
        }
        before = Some(ch);
    }
    out.push(&word[start..]);
    out
}

/// `text` made safe to use as a menu label: its "&"s show as they are.
pub fn escape_access_keys(text: &str) -> String {
    text.replace('&', "&&")
}

/// File name of a font fixture, e.g. `ms-sans-serif-11px-bold.font`.
pub fn fixture_name(face: &str, px: i32, bold: bool) -> String {
    let slug: String =
        face.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    format!("{slug}-{px}px{}.font", if bold { "-bold" } else { "" })
}

impl Font {
    pub fn new(name: String, bold: bool, height: i32, ascent: i32, mut glyphs: Vec<Glyph>) -> Result<Font, String> {
        glyphs.sort_by_key(|g| g.ch);
        if let Some(w) = glyphs.windows(2).find(|w| w[0].ch == w[1].ch) {
            return Err(format!("{name}: character {:?} appears twice", w[0].ch));
        }
        if let Some(g) = glyphs.iter().find(|g| g.ink.len() != (g.ink_w.max(0) * height) as usize) {
            return Err(format!("{name}: ink of {:?} has the wrong size", g.ch));
        }
        if glyphs.binary_search_by_key(&FALLBACK, |g| g.ch).is_err() {
            return Err(format!("{name}: needs a '{FALLBACK}' glyph"));
        }
        Ok(Font { name, bold, height, ascent, overhang: 0, glyphs, levels: Vec::new(), gray: Vec::new(), em: EmPx(0), dialog: false })
    }

    /// Smoothed letters (`gray`): `glyphs` with, per glyph, its ink box's share of ink (0..=255),
    /// pixel by pixel row by row. A glyph's `ink` is set where the share is at least half.
    pub fn new_gray(name: String, bold: bool, height: i32, ascent: i32, glyphs: Vec<(Glyph, Vec<u8>)>) -> Result<Font, String> {
        let mut glyphs = glyphs;
        glyphs.sort_by_key(|(g, _)| g.ch);
        if let Some((g, _)) = glyphs.iter().find(|(g, a)| a.len() != (g.ink_w.max(0) * height) as usize) {
            return Err(format!("{name}: the smoothing of {:?} has the wrong size", g.ch));
        }
        let (glyphs, gray): (Vec<Glyph>, Vec<Vec<u8>>) = glyphs
            .into_iter()
            .map(|(mut g, a)| {
                g.ink = a.iter().map(|&v| v >= 128).collect();
                (g, a)
            })
            .unzip();
        let font = Font::new(name, bold, height, ascent, glyphs)?;
        Ok(Font { gray, ..font })
    }

    /// The stored form of smoothed letters: b'G', the cell's height and baseline, then per letter
    /// its character (2 bytes, little-endian), advance, ink's start (signed) and width, and its
    /// share of ink, a byte a pixel.
    pub fn to_stored_gray(&self) -> Result<Vec<u8>, String> {
        let byte = |v: i32, what: &str| u8::try_from(v).map_err(|_| format!("{}: {what} {v} does not fit a byte", self.name));
        let mut out = vec![b'G', byte(self.height, "height")?, byte(self.ascent, "ascent")?];
        for (g, a) in self.glyphs.iter().zip(&self.gray) {
            let code = u16::try_from(g.ch as u32).map_err(|_| format!("{}: {:?} is beyond 16 bits", self.name, g.ch))?;
            out.extend(code.to_le_bytes());
            out.push(byte(g.advance, "advance")?);
            out.push(i8::try_from(g.ink_x).map_err(|_| format!("{}: ink start {} does not fit", self.name, g.ink_x))? as u8);
            out.push(byte(g.ink_w, "ink width")?);
            out.extend(a);
        }
        Ok(out)
    }

    /// Smoothed letters back from `to_stored_gray`'s bytes (an error, never a panic).
    pub fn from_stored_gray(bytes: &[u8], name: &str, bold: bool) -> Result<Font, String> {
        let short = || format!("{name}: the stored letters end early");
        let (height, ascent) = match bytes {
            [b'G', h, a, ..] => (i32::from(*h), i32::from(*a)),
            _ => return Err(format!("{name}: not stored smoothed letters")),
        };
        if ascent > height || height == 0 {
            return Err(format!("{name}: a baseline of {ascent} in a cell of {height}"));
        }
        let mut at = 3;
        let mut glyphs = Vec::new();
        while at < bytes.len() {
            let head = bytes.get(at..at + 5).ok_or_else(short)?;
            let ch = char::from_u32(u32::from(u16::from_le_bytes([head[0], head[1]]))).ok_or_else(|| format!("{name}: not a character"))?;
            let ink_w = i32::from(head[4]);
            let n = (ink_w * height) as usize;
            let share = bytes.get(at + 5..at + 5 + n).ok_or_else(short)?.to_vec();
            glyphs.push((Glyph { ch, advance: i32::from(head[2]), ink_x: i32::from(head[3] as i8), ink_w, ink: Vec::new() }, share));
            at += 5 + n;
        }
        Font::new_gray(name.to_string(), bold, height, ascent, glyphs)
    }

    /// `draw` for smoothed letters: the line's shares first (where two letters' boxes meet, the
    /// larger), then each pixel `back · (255 − a) / 255 + color · a / 255`, rounded.
    fn draw_gray(&self, fb: &mut Framebuffer, x: i32, y: i32, text: &str, color: u32) -> i32 {
        let mut pen = x;
        let mut cover: std::collections::BTreeMap<(i32, i32), u8> = std::collections::BTreeMap::new();
        for (ch, _) in extra::groups(text) {
            let pick = self.pick(ch);
            let (g, a) = match &pick {
                Pick::Own(i) => (&self.glyphs[*i], &self.gray[*i]),
                Pick::Extra(e) => (&e.glyph, &e.gray),
                Pick::Nothing => continue,
            };
            for row in 0..self.height {
                for col in 0..g.ink_w {
                    let v = a[(row * g.ink_w + col) as usize];
                    if v > 0 {
                        let e = cover.entry((pen + g.ink_x + col, y + row)).or_default();
                        *e = (*e).max(v);
                    }
                }
            }
            pen += g.advance;
        }
        for ((px, py), a) in cover {
            if px >= 0 && py >= 0 && px < fb.width && py < fb.height {
                let back = fb.get(px, py);
                let mix = |s: u32| {
                    let (b, f) = ((back >> s) & 255, (color >> s) & 255);
                    let a = u32::from(if f >= b { a } else { darker(a) }) + 1;
                    ((b * (256 - a) + f * a) >> 8) << s
                };
                fb.set(px, py, 0xFF00_0000 | mix(16) | mix(8) | mix(0));
            }
        }
        pen - x
    }

    /// ClearType letters: `glyphs` with, per glyph, its ink box's coverage levels (0..=6) of red,
    /// green and blue, pixel by pixel row by row (`ink_w` × height × 3). A glyph's `ink` is set
    /// where any channel is at least half covered (for measuring and finding capitals).
    pub fn new_smooth(name: String, height: i32, ascent: i32, glyphs: Vec<(Glyph, Vec<u8>)>) -> Result<Font, String> {
        let mut glyphs = glyphs;
        glyphs.sort_by_key(|(g, _)| g.ch);
        if let Some((g, _)) = glyphs.iter().find(|(g, l)| l.len() != (g.ink_w.max(0) * height * 3) as usize || l.iter().any(|&v| v > 6)) {
            return Err(format!("{name}: coverage of {:?} has the wrong size or level", g.ch));
        }
        let (glyphs, levels): (Vec<Glyph>, Vec<Vec<u8>>) = glyphs
            .into_iter()
            .map(|(mut g, l)| {
                g.ink = l.chunks(3).map(|p| p.iter().any(|&v| v >= 3)).collect();
                (g, l)
            })
            .unzip();
        let font = Font::new(name, false, height, ascent, glyphs)?;
        Ok(Font { levels, ..font })
    }

    /// Whether these are ClearType letters (`new_smooth`).
    pub fn is_smooth(&self) -> bool {
        !self.levels.is_empty()
    }

    /// The stored form of ClearType letters: b'C', the cell's height and baseline, then per letter
    /// its character (2 bytes, little-endian), advance, ink's start (signed) and width, and its
    /// coverage, 9 bits a pixel (red × 49 + green × 7 + blue), the first in the highest bit, the
    /// letter ending on a whole byte.
    pub fn to_stored_smooth(&self) -> Result<Vec<u8>, String> {
        let byte = |v: i32, what: &str| u8::try_from(v).map_err(|_| format!("{}: {what} {v} does not fit a byte", self.name));
        let mut out = vec![b'C', byte(self.height, "height")?, byte(self.ascent, "ascent")?];
        for (g, l) in self.glyphs.iter().zip(&self.levels) {
            let code = u16::try_from(g.ch as u32).map_err(|_| format!("{}: {:?} is beyond 16 bits", self.name, g.ch))?;
            out.extend(code.to_le_bytes());
            out.push(byte(g.advance, "advance")?);
            out.push(i8::try_from(g.ink_x).map_err(|_| format!("{}: ink start {} does not fit", self.name, g.ink_x))? as u8);
            out.push(byte(g.ink_w, "ink width")?);
            let pixels = l.len() / 3;
            let mut bits = vec![0u8; (pixels * 9).div_ceil(8)];
            for (p, c) in l.chunks(3).enumerate() {
                let v = u32::from(c[0]) * 49 + u32::from(c[1]) * 7 + u32::from(c[2]);
                for b in 0..9 {
                    if v & (0x100 >> b) != 0 {
                        let at = p * 9 + b;
                        bits[at / 8] |= 0x80 >> (at % 8);
                    }
                }
            }
            out.extend(bits);
        }
        Ok(out)
    }

    /// ClearType letters back from `to_stored_smooth`'s bytes (an error, never a panic).
    pub fn from_stored_smooth(bytes: &[u8], name: &str) -> Result<Font, String> {
        let short = || format!("{name}: the stored letters end early");
        let (height, ascent) = match bytes {
            [b'C', h, a, ..] => (i32::from(*h), i32::from(*a)),
            _ => return Err(format!("{name}: not stored ClearType letters")),
        };
        if ascent > height || height == 0 {
            return Err(format!("{name}: a baseline of {ascent} in a cell of {height}"));
        }
        let mut at = 3;
        let mut glyphs = Vec::new();
        while at < bytes.len() {
            let head = bytes.get(at..at + 5).ok_or_else(short)?;
            let ch = char::from_u32(u32::from(u16::from_le_bytes([head[0], head[1]]))).ok_or_else(|| format!("{name}: not a character"))?;
            let ink_w = i32::from(head[4]);
            let pixels = (ink_w * height) as usize;
            let n = (pixels * 9).div_ceil(8);
            let bits = bytes.get(at + 5..at + 5 + n).ok_or_else(short)?;
            let mut levels = Vec::with_capacity(pixels * 3);
            for p in 0..pixels {
                let v = (0..9).fold(0u32, |v, b| {
                    let k = p * 9 + b;
                    (v << 1) | u32::from(bits[k / 8] & (0x80 >> (k % 8)) != 0)
                });
                if v > 6 * 49 + 6 * 7 + 6 {
                    return Err(format!("{name}: a coverage beyond six sixths"));
                }
                levels.extend([(v / 49) as u8, (v / 7 % 7) as u8, (v % 7) as u8]);
            }
            glyphs.push((Glyph { ch, advance: i32::from(head[2]), ink_x: i32::from(head[3] as i8), ink_w, ink: Vec::new() }, levels));
            at += 5 + n;
        }
        Font::new_smooth(name.to_string(), height, ascent, glyphs)
    }

    pub fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }

    /// The stored form of the letters (`stored`): the cell's height, its baseline and the
    /// overhang (a byte each), then per letter its character (2 bytes, little-endian), advance,
    /// ink's start (signed) and ink's width (a byte each) and its ink, `ink_w` × height bits row by
    /// row, the first pixel in the highest bit.
    pub fn to_stored(&self) -> Result<Vec<u8>, String> {
        let byte = |v: i32, what: &str| u8::try_from(v).map_err(|_| format!("{}: {what} {v} does not fit a byte", self.name));
        let mut out = vec![byte(self.height, "height")?, byte(self.ascent, "ascent")?, byte(self.overhang, "overhang")?];
        for g in &self.glyphs {
            let code = u16::try_from(g.ch as u32).map_err(|_| format!("{}: {:?} is beyond 16 bits", self.name, g.ch))?;
            out.extend(code.to_le_bytes());
            out.push(byte(g.advance, "advance")?);
            out.push(i8::try_from(g.ink_x).map_err(|_| format!("{}: ink start {} does not fit", self.name, g.ink_x))? as u8);
            out.push(byte(g.ink_w, "ink width")?);
            let mut bits = vec![0u8; g.ink.len().div_ceil(8)];
            for (k, _) in g.ink.iter().enumerate().filter(|(_, on)| **on) {
                bits[k / 8] |= 0x80 >> (k % 8);
            }
            out.extend(bits);
        }
        Ok(out)
    }

    /// Letters back from `to_stored`'s bytes (an error, never a panic, on bytes that are not).
    pub fn from_stored(bytes: &[u8], name: &str, bold: bool) -> Result<Font, String> {
        let short = || format!("{name}: the stored letters end early");
        let (&height, &ascent, &overhang) = match bytes {
            [h, a, o, ..] => (h, a, o),
            _ => return Err(short()),
        };
        let height = i32::from(height);
        // The baseline lies within the cell.
        if i32::from(ascent) > height || height == 0 {
            return Err(format!("{name}: a baseline of {ascent} in a cell of {height}"));
        }
        let mut at = 3;
        let mut glyphs = Vec::new();
        while at < bytes.len() {
            let head = bytes.get(at..at + 5).ok_or_else(short)?;
            let ch = char::from_u32(u32::from(u16::from_le_bytes([head[0], head[1]]))).ok_or_else(|| format!("{name}: not a character"))?;
            let ink_w = i32::from(head[4]);
            let pixels = (ink_w * height) as usize;
            let bits = bytes.get(at + 5..at + 5 + pixels.div_ceil(8)).ok_or_else(short)?;
            glyphs.push(Glyph {
                ch,
                advance: i32::from(head[2]),
                ink_x: i32::from(head[3] as i8),
                ink_w,
                ink: (0..pixels).map(|k| bits[k / 8] & (0x80 >> (k % 8)) != 0).collect(),
            });
            at += 5 + pixels.div_ceil(8);
        }
        Ok(Font::new(name.to_string(), bold, height, i32::from(ascent), glyphs)?.with_overhang(i32::from(overhang)))
    }

    /// The same font with GDI's overhang (see `overhang`).
    pub fn with_overhang(self, overhang: i32) -> Font {
        Font { overhang, ..self }
    }

    /// The font as its era drew it: `PERIOD_GLYPHS` applied (rows that do not fit the glyph
    /// are left alone).
    pub fn with_period_glyphs(mut self) -> Font {
        for &(name, bold, ch, row, pixels) in PERIOD_GLYPHS {
            if !self.name.eq_ignore_ascii_case(name) || self.bold != bold || row >= self.height as usize {
                continue;
            }
            if let Some(g) = self.glyphs.iter_mut().find(|g| g.ch == ch && g.ink_w as usize == pixels.len()) {
                let w = g.ink_w as usize;
                for (cell, b) in g.ink[row * w..(row + 1) * w].iter_mut().zip(pixels.bytes()) {
                    *cell = b == b'#';
                }
            }
        }
        self
    }

    /// The bold of Explorer's menus in Windows 2000 (`EXPLORER_BOLD_SHAPES`), for Tahoma Bold;
    /// `None` for any other font (nothing differs).
    pub fn explorer_bold(&self) -> Option<Font> {
        if !self.name.eq_ignore_ascii_case("Tahoma") || !self.bold {
            return None;
        }
        let mut font = self.clone();
        let height = font.height as usize;
        for &(ch, wider, rows) in EXPLORER_BOLD_SHAPES {
            if let Some(g) = font.glyphs.iter_mut().find(|g| g.ch == ch) {
                let old_w = g.ink_w as usize;
                let Some(first) = (0..height).find(|&r| g.ink[r * old_w..(r + 1) * old_w].iter().any(|&p| p)) else { continue };
                let w = rows[0].len();
                if first + rows.len() > height {
                    continue;
                }
                let mut ink = vec![false; w * height];
                for (k, row) in rows.iter().enumerate() {
                    for (x, b) in row.bytes().enumerate() {
                        ink[(first + k) * w + x] = b == b'#';
                    }
                }
                g.ink = ink;
                g.ink_w = w as i32;
                g.advance += wider;
            }
        }
        Some(font)
    }

    /// The glyph for `ch`. If the font does not have it: nothing for an invisible mark
    /// (`invisible`); for an East Asian character, the one fetched from today's Windows
    /// (`extra`); else the glyph of its stand-in if the font has that (`stand_in`); else one
    /// fetched; else '?'. Every width and every drawing goes through here, so labels, menus,
    /// tooltips and text fields all agree, one glyph for each character.
    pub fn glyph(&self, ch: char) -> GlyphRef<'_> {
        match self.pick(ch) {
            Pick::Own(i) => GlyphRef::Own(&self.glyphs[i]),
            Pick::Extra(e) => GlyphRef::Fetched(e),
            Pick::Nothing => GlyphRef::Own(&NOTHING),
        }
    }

    /// The width each character of `text` takes as shown: a display group (`extra::groups`: a
    /// decomposed Hangul syllable or voiced kana) gives its composed glyph's width to its first
    /// character and 0 to the rest, so the widths add up to `measure`'s at every group's end.
    pub fn advances(&self, text: &str) -> Vec<i32> {
        let mut out = Vec::with_capacity(text.len());
        for (shown, n) in extra::groups(text) {
            out.push(self.glyph(shown).advance);
            out.extend(std::iter::repeat_n(0, n - 1));
        }
        out
    }

    /// `glyph`'s choice for `ch`. Without a source of fetched characters (the headless tests) it is
    /// the choice of before, character for character.
    fn pick(&self, ch: char) -> Pick {
        let find = |c: char| self.glyphs.binary_search_by_key(&c, |g| g.ch).ok();
        if let Some(i) = find(ch) {
            return Pick::Own(i);
        }
        if invisible(ch) {
            return Pick::Nothing;
        }
        let fetched = |font: &Font| font.extra(ch).map(Pick::Extra);
        // The round dots as the bullet first (Bevel95's own rule), then East Asian characters
        // fetched before the best fit (a fullwidth letter stays fullwidth), then the best fit
        // (Windows 95's near letter: Latin letters keep the old fonts), then any other fetched.
        let dot = matches!(ch, '\u{25CF}' | '\u{2B24}' | '\u{26AB}');
        if !dot
            && extra::east_asian(ch)
            && let Some(p) = fetched(self)
        {
            return p;
        }
        if let Some(i) = stand_in(ch).and_then(find) {
            return Pick::Own(i);
        }
        if !dot
            && !extra::east_asian(ch)
            && let Some(p) = fetched(self)
        {
            return p;
        }
        Pick::Own(find(FALLBACK).expect("Font::new checked that '?' exists"))
    }

    /// The pixels per em of the letters (the stored faces' own; else the cell less 2, as MS Sans
    /// Serif's and Tahoma's 8 pt in a cell of 13).
    fn em_px(&self) -> i32 {
        if self.em.0 > 0 { self.em.0 } else { (self.height - 2).max(1) }
    }

    /// Width of `text` in pixels (the sum of the advances of its display groups: `extra::groups`;
    /// for text without decomposed Hangul or kana, one per character as always).
    pub fn measure(&self, text: &str) -> i32 {
        extra::groups(text).map(|(c, _)| self.glyph(c).advance).sum()
    }

    /// Draws `text` with the top of the font's cell at `y`. Returns the width drawn.
    pub fn draw(&self, fb: &mut Framebuffer, x: i32, y: i32, text: &str, color: u32) -> i32 {
        if !self.gray.is_empty() {
            return self.draw_gray(fb, x, y, text, color);
        }
        if self.is_smooth() {
            return self.draw_smooth(fb, x, y, text, color, x);
        }
        let mut pen = x;
        for (ch, _) in extra::groups(text) {
            let g = self.glyph(ch);
            for row in 0..self.height {
                for col in 0..g.ink_w {
                    if g.ink[(row * g.ink_w + col) as usize] {
                        fb.set(pen + g.ink_x + col, y + row, color);
                    }
                }
            }
            pen += g.advance;
        }
        pen - x
    }

    /// `draw` for ClearType letters: the whole line's coverage first (where two letters' boxes
    /// meet, each channel keeps the larger level), then laid over what `fb` holds, channel by
    /// channel (`cleartype::blend`).
    /// Windows 7's dialog letters clipped at `clip` rather than where the text starts (a list box's
    /// row: the first letter's ClearType edge left of the pen shows inside the row). Other fonts
    /// draw as `draw` does.
    pub fn draw_clipped(&self, fb: &mut Framebuffer, clip: i32, x: i32, y: i32, text: &str, color: u32) -> i32 {
        if !self.gray.is_empty() || !self.is_smooth() {
            return self.draw(fb, x, y, text, color);
        }
        self.draw_smooth(fb, x, y, text, color, clip)
    }

    fn draw_smooth(&self, fb: &mut Framebuffer, x: i32, y: i32, text: &str, color: u32, clip: i32) -> i32 {
        let mut pen = x;
        let mut cover: std::collections::BTreeMap<(i32, i32), [u8; 3]> = std::collections::BTreeMap::new();
        for (ch, _) in extra::groups(text) {
            let pick = self.pick(ch);
            let (g, l) = match &pick {
                Pick::Own(i) => (&self.glyphs[*i], &self.levels[*i]),
                Pick::Extra(e) => (&e.glyph, &e.levels),
                Pick::Nothing => continue,
            };
            for row in 0..self.height {
                for col in 0..g.ink_w {
                    let p = ((row * g.ink_w + col) * 3) as usize;
                    let k = [l[p], l[p + 1], l[p + 2]];
                    if k != [0, 0, 0] {
                        let e = cover.entry((pen + g.ink_x + col, y + row)).or_default();
                        for c in 0..3 {
                            e[c] = if self.dialog { (e[c] + k[c]).min(6) } else { e[c].max(k[c]) };
                        }
                    }
                }
            }
            pen += g.advance;
        }
        for ((px, py), k) in cover {
            if px >= if self.dialog { clip.max(0) } else { 0 } && py >= 0 && px < fb.width && py < fb.height {
                let back = fb.get(px, py);
                fb.set(px, py, crate::cleartype::blend(back, color, k));
            }
        }
        pen - x
    }

    /// ClearType letters as Windows 7 draws them onto glass (an Aero preview's title): one share of
    /// `color` a pixel, read off its red, green and blue levels by `COMPOSITED[r + 2g + b]`
    /// (measured on the Windows 7 VM over two backdrops, 2026-12-09; where two letters' boxes
    /// meet, each channel keeps the larger level first). Other fonts draw as `draw`.
    pub fn draw_composited(&self, fb: &mut Framebuffer, x: i32, y: i32, text: &str, color: u32) -> i32 {
        if self.levels.is_empty() {
            return self.draw(fb, x, y, text, color);
        }
        let mut pen = x;
        let mut cover: std::collections::BTreeMap<(i32, i32), [u8; 3]> = std::collections::BTreeMap::new();
        for (ch, _) in extra::groups(text) {
            let pick = self.pick(ch);
            let (g, l) = match &pick {
                Pick::Own(i) => (&self.glyphs[*i], &self.levels[*i]),
                Pick::Extra(e) => (&e.glyph, &e.levels),
                Pick::Nothing => continue,
            };
            for row in 0..self.height {
                for col in 0..g.ink_w {
                    let p = ((row * g.ink_w + col) * 3) as usize;
                    if l[p..p + 3] != [0, 0, 0] {
                        let e = cover.entry((pen + g.ink_x + col, y + row)).or_default();
                        for c in 0..3 {
                            e[c] = e[c].max(l[p + c]);
                        }
                    }
                }
            }
            pen += g.advance;
        }
        let (w, h) = (fb.width, fb.height);
        for ((px, py), k) in cover.into_iter().filter(|((px, py), _)| *px >= 0 && *py >= 0 && *px < w && *py < h) {
            let a = u32::from(COMPOSITED[usize::from(k[0] + 2 * k[1] + k[2]).min(24)]);
            let back = fb.get(px, py);
            let mix = |s: u32| ((((back >> s) & 255) * (255 - a) + ((color >> s) & 255) * a + 127) / 255) << s;
            fb.set(px, py, (back & 0xFF00_0000) | mix(16) | mix(8) | mix(0));
        }
        pen - x
    }

    /// Draws a menu label (see `split_access_key`) with the top left of the cell at `(x, y)`, shortened
    /// with "..." to `max_w`. With `show_key`, the access key is underlined the way Windows
    /// does it: on the cell's bottom row, across the character's whole advance plus the
    /// overhang (checked against GDI's DrawText by a test in the Windows crate). Returns the
    /// width drawn.
    pub fn draw_label(
        &self,
        fb: &mut Framebuffer,
        (x, y): (i32, i32),
        label: &str,
        max_w: i32,
        color: u32,
        show_key: bool,
    ) -> i32 {
        let (text, key) = split_access_key(label);
        let shown = self.elide(&text, max_w);
        let width = self.draw(fb, x, y, &shown, color);
        let cut_short = shown != text;
        if let (true, Some(k), false) = (show_key, key, cut_short) {
            let before: String = text.chars().take(k).collect();
            if let Some(ch) = text.chars().nth(k) {
                fb.hline(x + self.measure(&before), y + self.height - 1, self.glyph(ch).advance + self.overhang, color);
            }
        }
        width
    }

    /// Where `draw_label` underlines the access key: from this far right of the label's start,
    /// this wide (None: no access key, or the label is cut short to `max_w`).
    pub fn key_underline(&self, label: &str, max_w: i32) -> Option<(i32, i32)> {
        let (text, key) = split_access_key(label);
        if self.elide(&text, max_w) != text {
            return None;
        }
        let k = key?;
        let ch = text.chars().nth(k)?;
        let before: String = text.chars().take(k).collect();
        Some((self.measure(&before), self.glyph(ch).advance + self.overhang))
    }

    /// Width of a menu label without its access-key marker.
    pub fn measure_label(&self, label: &str) -> i32 {
        self.measure(&split_access_key(label).0)
    }

    /// `text` shortened to fit `max_w` pixels, ending in "..." like Windows' DrawText with
    /// DT_END_ELLIPSIS. Unchanged if it already fits.
    pub fn elide(&self, text: &str, max_w: i32) -> String {
        if self.measure(text) <= max_w {
            return text.to_string();
        }
        let dots_w = self.measure("...");
        let mut out = String::new();
        if dots_w > max_w {
            // Not even "..." fits: show as many dots as do.
            let dot = self.glyph('.').advance.max(1);
            out.extend(std::iter::repeat_n('.', (max_w / dot).clamp(0, 3) as usize));
            return out;
        }
        // Whole display groups (a decomposed syllable is never cut in two), each kept in its own
        // characters.
        let mut w = 0;
        let mut rest = text.chars();
        for (shown, n) in extra::groups(text) {
            let a = self.glyph(shown).advance;
            if w + a + dots_w > max_w {
                break;
            }
            w += a;
            out.extend(rest.by_ref().take(n));
        }
        out.push_str("...");
        out
    }

    /// The fixture text format: a header, then for each glyph a line
    /// `glyph <code point> <advance> <ink_x> <ink_w>` followed by `height` rows of
    /// `#`/`.` (no rows when `ink_w` is 0).
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(s, "{MAGIC}");
        let _ = writeln!(s, "name {}", self.name);
        let _ = writeln!(s, "bold {}", u8::from(self.bold));
        let _ = writeln!(s, "height {}", self.height);
        let _ = writeln!(s, "ascent {}", self.ascent);
        if self.overhang != 0 {
            let _ = writeln!(s, "overhang {}", self.overhang);
        }
        for g in &self.glyphs {
            let _ = writeln!(s, "glyph {} {} {} {}", g.ch as u32, g.advance, g.ink_x, g.ink_w);
            if g.ink_w > 0 {
                for row in g.ink.chunks(g.ink_w as usize) {
                    s.extend(row.iter().map(|&on| if on { '#' } else { '.' }));
                    s.push('\n');
                }
            }
        }
        s
    }

    /// Reads the format written by `to_text`. Accepts CRLF line endings.
    pub fn parse(src: &str) -> Result<Font, String> {
        let lines: Vec<&str> = src.lines().collect();
        let err = |i: usize, msg: &str| format!("font fixture line {}: {msg}", i + 1);
        let field = |i: usize, key: &str| -> Result<&str, String> {
            let line = lines.get(i).ok_or_else(|| err(i, "unexpected end of file"))?;
            line.strip_prefix(key)
                .and_then(|rest| rest.strip_prefix(' '))
                .ok_or_else(|| err(i, &format!("expected `{key} ...`")))
        };
        let number = |i: usize, key: &str| -> Result<i32, String> {
            field(i, key)?.parse().map_err(|_| err(i, &format!("`{key}` is not a number")))
        };
        if lines.first() != Some(&MAGIC) {
            return Err(err(0, "not a bevel95 font fixture"));
        }
        let name = field(1, "name")?.to_string();
        let bold = number(2, "bold")? != 0;
        let height = number(3, "height")?;
        let ascent = number(4, "ascent")?;
        let mut i = 5;
        // Optional: only fonts that have one say so.
        let overhang = if lines.get(i).is_some_and(|l| l.starts_with("overhang ")) {
            i += 1;
            number(5, "overhang")?
        } else {
            0
        };
        let mut glyphs = Vec::new();
        while i < lines.len() {
            let nums: Vec<i32> = field(i, "glyph")?
                .split(' ')
                .map(str::parse)
                .collect::<Result<_, _>>()
                .map_err(|_| err(i, "glyph line has a bad number"))?;
            let &[code, advance, ink_x, ink_w] = nums.as_slice() else {
                return Err(err(i, "glyph line needs 4 numbers"));
            };
            let ch = u32::try_from(code).ok().and_then(char::from_u32).ok_or_else(|| err(i, "bad code point"))?;
            i += 1;
            let mut ink = Vec::new();
            if ink_w > 0 {
                for _ in 0..height {
                    let row = lines.get(i).ok_or_else(|| err(i, "missing glyph row"))?;
                    if row.len() != ink_w as usize {
                        return Err(err(i, "glyph row has the wrong width"));
                    }
                    for b in row.bytes() {
                        ink.push(match b {
                            b'#' => true,
                            b'.' => false,
                            _ => return Err(err(i, "glyph rows may only contain # and .")),
                        });
                    }
                    i += 1;
                }
            }
            glyphs.push(Glyph { ch, advance, ink_x, ink_w, ink });
        }
        Ok(Font { overhang, ..Font::new(name, bold, height, ascent, glyphs)? })
    }
}

#[cfg(test)]
mod stored_tests {
    use super::*;

    /// Every built-in font reads, with every alphabet's letters (the review of brief 89).
    #[test]
    fn every_stored_font_reads() {
        for (face, px, bold) in stored_list() {
            let font = stored(face, px, bold).unwrap();
            // Fixedsys is code page 1252's 224 letters, each 8 wide (Notepad's font file).
            if face == "Fixedsys" {
                assert_eq!(font.glyphs().len(), 224);
                assert!(font.glyphs().iter().all(|g| g.advance == 8));
            } else if face == "System" {
                // Windows 3.1's System font: the same 224 bytes, its letters of their own widths.
                assert_eq!(font.glyphs().len(), 224);
                assert_eq!(font.height, 16);
            } else {
                assert_eq!(font.glyphs().len(), 468, "{face} {px} {bold}");
            }
            assert_eq!(font.glyph('?').ch, '?');
            assert!(font.ascent <= font.height);
            assert_eq!(Font::from_stored(&font.to_stored().unwrap(), face, bold).unwrap(), font, "round trip");
        }
        assert!(stored("Arial", 11, false).is_none(), "not stored: none");
    }

    /// Windows 7's own letters read at every size (brief 120): every alphabet's 468 letters, the
    /// italic's printable ASCII, a round trip through the stored form, and a size between or beyond
    /// the five taking the nearest lower one.
    #[test]
    fn windows_7_letters_read() {
        for px in [12, 15, 18, 21, 24] {
            let font = segoe(px, false);
            assert!(font.is_smooth());
            assert_eq!(font.glyphs().len(), 468, "{px}");
            assert_eq!(segoe(px, true).glyphs().len(), 95, "{px} italic");
            assert_eq!(Font::from_stored_smooth(&font.to_stored_smooth().unwrap(), "Segoe UI").unwrap(), *font);
        }
        assert_eq!(segoe(17, false).height, segoe(15, false).height);
        assert_eq!(segoe(40, false).height, segoe(24, false).height);
        assert!(Font::from_stored_smooth(&[b'C', 3], "x").is_err());
    }

    /// Bytes that are not stored letters are an error, never a panic (the review of brief 89).
    #[test]
    fn bad_bytes_are_an_error() {
        let good = stored("MS Sans Serif", 11, false).unwrap().to_stored().unwrap();
        let mut bad: Vec<(&str, Vec<u8>)> = vec![
            ("nothing", Vec::new()),
            ("a short head", vec![13, 11]),
            ("a baseline below the cell", { let mut b = good.clone(); b[1] = 14; b }),
            ("a cell of no height", { let mut b = good.clone(); b[0] = 0; b[1] = 0; b }),
            ("cut in a letter's head", good[..good.len().min(3 + 3)].to_vec()),
            ("cut in a letter's ink", good[..good.len() - 1].to_vec()),
            ("no letters ('?' missing)", good[..3].to_vec()),
            ("half a surrogate", { let mut b = good[..3].to_vec(); b.extend([0x00, 0xD8, 5, 0, 0]); b }),
        ];
        // Every length the good bytes can be cut to, and a byte changed anywhere in the head.
        for n in [4, 7, 8, 9, 100, 1000] {
            bad.push(("cut", good[..n.min(good.len() - 1)].to_vec()));
        }
        for (what, bytes) in bad {
            assert!(Font::from_stored(&bytes, "test", false).is_err(), "{what}");
        }
        for k in 0..good.len().min(64) {
            let mut b = good.clone();
            b[k] = b[k].wrapping_add(0x5A);
            let _ = Font::from_stored(&b, "test", false);
        }
    }
}

#[cfg(test)]
mod tests {    use super::*;

    /// A 3px-tall test font: "a" is 2 wide, "?" is 1 wide, "." is 1 wide, " " is blank.
    fn tiny() -> Font {
        let g = |ch, advance, ink_w, ink: &[u8]| Glyph {
            ch,
            advance,
            ink_x: 0,
            ink_w,
            ink: ink.iter().map(|&b| b == 1).collect(),
        };
        let glyphs = vec![
            g('a', 3, 2, &[1, 1, 1, 0, 1, 1]),
            g('?', 2, 1, &[1, 0, 1]),
            g('.', 2, 1, &[0, 0, 1]),
            g(' ', 2, 0, &[]),
        ];
        Font::new("Tiny".into(), false, 3, 2, glyphs).unwrap()
    }

    #[test]
    fn fixture_round_trip() {
        let f = tiny();
        let text = f.to_text();
        assert_eq!(Font::parse(&text).unwrap(), f);
        assert_eq!(Font::parse(&text.replace('\n', "\r\n")).unwrap(), f, "CRLF must parse too");
        let bold = Font { overhang: 1, ..tiny() };
        assert_eq!(Font::parse(&bold.to_text()).unwrap(), bold);
    }

    #[test]
    fn overhang_lengthens_the_access_key_underline() {
        let f = Font { overhang: 1, ..tiny() };
        let mut fb = Framebuffer::new(9, 3, 0);
        f.draw_label(&mut fb, (0, 0), "&aa", 100, 9, true);
        assert_eq!((0..5).map(|x| fb.get(x, 2)).collect::<Vec<_>>(), [9, 9, 9, 9, 9]);
        assert_eq!(fb.get(4, 1), 0, "the underline is one row; x = 4 has only the second a's ink at row 2");
    }

    #[test]
    fn missing_characters_fall_back_to_question_mark() {
        let f = tiny();
        assert_eq!(f.glyph('Ж').ch, '?');
        assert_eq!(f.measure("aЖ"), 3 + 2);
        // A stand-in the font lacks too: still "?" (tiny has no "L", no bullet).
        assert_eq!(f.glyph('\u{0141}').ch, '?');
        assert_eq!(f.glyph('\u{25CF}').ch, '?');
    }

    #[test]
    fn missing_characters_take_windows_best_fit() {
        // The cases Windows 95's best fit to code page 1252 turned into a near character.
        let cases = [
            ('\u{0141}', 'L'),
            ('\u{0107}', 'c'),
            ('\u{2011}', '-'),
            ('\u{2009}', ' '),
            ('\u{202F}', '\u{A0}'),
            ('\u{FF01}', '!'),
        ];
        for (from, to) in cases {
            assert_eq!(crate::best_fit::best_fit(from), Some(to), "U+{:04X}", from as u32);
        }
        // Not in the table: what has no near character, and what code page 1252 has itself.
        for ch in ['\u{25CF}', 'Ж', 'a', '\u{20AC}', '\u{1F600}'] {
            assert_eq!(crate::best_fit::best_fit(ch), None, "U+{:04X}", ch as u32);
        }
        // In letters of code page 1252 alone (the fixtures).
        let f = Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap();
        assert_eq!(f.glyph('\u{0141}'), f.glyph('L'));
        assert_eq!(f.measure("\u{0141}\u{00F3}d\u{017A}"), f.measure("L\u{00F3}dz"));
        assert_eq!(f.glyph('\u{202F}'), f.glyph('\u{A0}'));
        assert_eq!(f.glyph('Ж').ch, '?');
        // The stored letters have the other alphabets' own: no stand-in is needed there.
        let stored = ms_sans_serif();
        assert_eq!(stored.glyph('\u{0141}').ch, '\u{0141}');
        assert_eq!(stored.glyph('Ж').ch, 'Ж');
        assert_eq!(stored.glyph('\u{202F}'), stored.glyph('\u{A0}'));
        assert_eq!(stored.glyph('\u{0634}').ch, '?', "Arabic: not stored, '?' as before");
    }

    #[test]
    fn round_dots_are_bullets_and_invisible_marks_nothing() {
        let f = ms_sans_serif();
        for dot in ['\u{25CF}', '\u{2B24}', '\u{26AB}'] {
            assert_eq!(f.glyph(dot), f.glyph('\u{2022}'));
        }
        // An editor's title of an unsaved file.
        assert_eq!(f.measure("\u{25CF} notes"), f.measure("\u{2022} notes"));
        let marks = ['\u{200B}', '\u{200F}', '\u{202A}', '\u{202E}', '\u{2060}', '\u{2064}', '\u{FE00}', '\u{FE0F}'];
        for mark in marks.into_iter().chain(['\u{FEFF}']) {
            assert_eq!((f.glyph(mark).advance, f.glyph(mark).ink_w), (0, 0), "U+{:04X}", mark as u32);
        }
        assert_eq!(f.measure("a\u{200B}b\u{FEFF}"), f.measure("ab"));
        let (mut with, mut without) = (Framebuffer::new(40, 13, 0), Framebuffer::new(40, 13, 0));
        assert_eq!(f.draw(&mut with, 0, 0, "\u{200E}ab\u{FE0F}", 9), f.draw(&mut without, 0, 0, "ab", 9));
        assert_eq!(with.pixels, without.pixels);
        // Next to them, the ranges' neighbours are not invisible: "?" (U+2010 is a hyphen by
        // best fit).
        assert_eq!(f.glyph('\u{2065}').ch, '?');
        assert_eq!(f.glyph('\u{2010}'), f.glyph('-'));
    }

    #[test]
    fn character_counts_stay_one_glyph_each() {
        // An access key after a character the font lacks is underlined under its own letter,
        // and a shortened label keeps whole characters.
        let f = ms_sans_serif();
        let (mut a, mut b) = (Framebuffer::new(80, 13, 0), Framebuffer::new(80, 13, 0));
        f.draw_label(&mut a, (0, 0), "\u{25CF}\u{200B}&Save", 100, 9, true);
        f.draw_label(&mut b, (0, 0), "\u{2022}&Save", 100, 9, true);
        assert_eq!(a.pixels, b.pixels);
        let short = f.elide("\u{25CF} a long title of an unsaved file", 60);
        assert!(short.starts_with('\u{25CF}') && short.ends_with("..."));
        assert!(f.measure(&short) <= 60);
    }

    #[test]
    fn draw_places_ink_and_returns_width() {
        let f = tiny();
        let mut fb = Framebuffer::new(6, 3, 0);
        assert_eq!(f.draw(&mut fb, 0, 0, "aa", 9), 6);
        #[rustfmt::skip]
        let want = [
            9, 9, 0, 9, 9, 0,
            9, 0, 0, 9, 0, 0,
            9, 9, 0, 9, 9, 0,
        ];
        assert_eq!(fb.pixels, want);
    }

    #[test]
    fn elide_matches_dt_end_ellipsis_shape() {
        let f = tiny(); // "a" = 3px, "." = 2px, so "..." = 6px
        assert_eq!(f.elide("aaa", 9), "aaa");
        assert_eq!(f.elide("aaaa", 9), "a...");
        assert_eq!(f.elide("aaaa", 6), "...");
        assert_eq!(f.elide("aaaa", 4), "..");
        assert_eq!(f.elide("aaaa", 0), "");
    }

    #[test]
    fn access_keys() {
        assert_eq!(split_access_key("Sh&ut Down..."), ("Shut Down...".to_string(), Some(2)));
        assert_eq!(split_access_key("&Programs"), ("Programs".to_string(), Some(0)));
        assert_eq!(split_access_key("Tom && Jerry"), ("Tom & Jerry".to_string(), None));
        assert_eq!(split_access_key(&escape_access_keys("AT&T")), ("AT&T".to_string(), None));
        assert_eq!(split_access_key("plain"), ("plain".to_string(), None));
    }

    #[test]
    fn access_key_underline_sits_on_the_bottom_row_under_the_whole_advance() {
        let f = tiny(); // 3px tall; "a" advances 3
        let mut fb = Framebuffer::new(9, 3, 0);
        f.draw_label(&mut fb, (0, 0), "a&a", 100, 9, true);
        // Bottom row (y = 2): the underline covers x 3..=5, the second a's whole advance.
        assert_eq!((3..6).map(|x| fb.get(x, 2)).collect::<Vec<_>>(), [9, 9, 9]);
        assert_eq!(fb.get(2, 2), 0, "nothing under the first a's empty third column");
    }

    #[test]
    fn fold_takes_case_out_in_every_alphabet() {
        assert_eq!(fold("Программы"), "программы");
        assert_eq!(fold("ΠΡΟΓΡΆΜΜΑΤΑ"), "προγράμματα");
        assert_eq!(fold("ŁÓDŹ Česká"), "łódź česká");
        assert_eq!(fold("İstanbul"), "istanbul");
        assert_eq!(fold("ISPARTA ılık"), "isparta ilik");
        assert_eq!(fold("Ελληνικός"), fold("ΕΛΛΗΝΙΚΌΣ"));
        assert_eq!(fold("ĖĮŲ Āā"), "ėįų āā");
        for s in ["İı", "ΣΑΣ", "Straße", "Ǆ"] {
            assert_eq!(fold(s).chars().count(), s.chars().count(), "{s}");
        }
    }

    #[test]
    fn same_name_as_windows_compares_names() {
        assert!(same_name("Файл", "ФАЙЛ"));
        assert!(same_name("Ελληνικά", "ΕΛΛΗΝΙΚΆ"));
        assert!(same_name("łódź", "ŁÓDŹ"));
        assert!(same_name("Readme", "README"));
        assert!(!same_name("straße", "STRASSE"));
        assert!(!same_name("Файл", "Файлы"));
    }

    #[test]
    fn east_asian_words_break_between_characters() {
        assert_eq!(pieces("Projects"), ["Projects"]);
        assert_eq!(pieces(""), [""]);
        assert_eq!(pieces("日本語"), ["日", "本", "語"]);
        assert_eq!(pieces("新しいフォルダ.txt"), ["新", "し", "い", "フォ", "ル", "ダ.txt"]);
        assert_eq!(pieces("「資料」"), ["「資", "料」"]);
        assert_eq!(pieces("C中文"), ["C", "中", "文"]);
    }

    #[test]
    fn fixture_names() {
        assert_eq!(fixture_name("MS Sans Serif", 11, false), "ms-sans-serif-11px.font");
        assert_eq!(fixture_name("Tahoma", 11, true), "tahoma-11px-bold.font");
    }
}
