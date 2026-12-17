//! Notepad (2026-12-01; the owner: "we should get agents tracing basic notepad (single font / size,
//! single format)"): Windows 98's NOTEPAD.EXE 4.10.1998, measured on the owner's Reference PC
//! (`private/probes/notepad/notes.md`). One font at one size, the look's own: Fixedsys 8 x 15
//! (`fixedsys`); one format (`encoding`); the text in blocks of lines (`text`); the window, its keys,
//! mouse, scroll bars and menus (`window`, `menus`); the Find window (`find`).

use std::sync::LazyLock;

use crate::text::Font;

pub mod encoding;
pub mod find;
pub mod goto;
pub mod menus;
pub mod settings;
pub mod text;
pub mod window;

pub use window::{NotepadWindow, Part};

/// Notepad's letters in 95 and 98: Fixedsys, 8 x 15, code page 1252's 224 letters (`text::stored`).
pub fn fixedsys() -> &'static Font {
    static FONT: LazyLock<Font> = LazyLock::new(|| crate::text::stored(FACE, CELL_H, false).expect("the stored Fixedsys letters"));
    &FONT
}

/// Notepad's letters in 2000 and XP: Lucida Console 10 pt, 8 x 13 (`text::stored`).
pub fn lucida_console() -> &'static Font {
    static FONT: LazyLock<Font> = LazyLock::new(|| {
        let stored = crate::text::stored(LUCIDA, LUCIDA_H, false).expect("the stored Lucida Console letters");
        // 2000's and XP's lucon.ttf (an older file than this PC's) draws the comma one pixel further
        // left, the same ink (`win2000-truecolor-notepad-typed`: the only letter that differs).
        let glyphs = stored.glyphs().iter().map(|g| if g.ch == ',' { crate::text::Glyph { ink_x: g.ink_x - 1, ..g.clone() } } else { g.clone() }).collect();
        Font::new(stored.name.clone(), false, stored.height, stored.ascent, glyphs).expect("the Lucida Console letters")
    });
    &FONT
}

/// Which Windows' Notepad a window is (decisions.md, "Notepad in the 95, 2000 and XP looks"): 95's
/// NOTEPAD.EXE 4.00.950, 98's 4.10.1998, 2000's 5.00.2140.1, XP's 5.1.2600.5512. Chosen by the look
/// (`of`): the 2000 look under the XP style is XP's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    Win95,
    Win98,
    Win2000,
    WinXp,
}

impl Edition {
    /// The edition of the look `era`, `xp`: under XP's style (`Colors::luna`).
    pub fn of(era: crate::theme::Era, xp: bool) -> Edition {
        use crate::theme::Era;
        match era {
            Era::Win95 => Edition::Win95,
            Era::Win98 => Edition::Win98,
            Era::Win2000 if xp => Edition::WinXp,
            Era::Win2000 => Edition::Win2000,
        }
    }

    /// 95 and 98 draw in Fixedsys; 2000 and XP in Lucida Console (both 8 wide).
    pub fn lucida(self) -> bool {
        matches!(self, Edition::Win2000 | Edition::WinXp)
    }

    /// The letters' face.
    pub fn font(self) -> &'static Font {
        if self.lucida() { lucida_console() } else { fixedsys() }
    }

    /// The first window's size (the classic picture's; XP's frame adds its taller caption): Windows'
    /// default size on an 800 x 600 screen, 600 x 411 in 95, 98 and 2000; XP's whole window 600 x 404
    /// (`winxp-truecolor-notepad-first-start-window`: its taller taskbar leaves less), so 396 under
    /// the 8 rows XP's caption adds.
    pub fn first_window(self) -> (i32, i32) {
        if self == Edition::WinXp { (600, 396) } else { window::FIRST_WINDOW }
    }

    /// A cell's height: Fixedsys' 15, Lucida Console's 13.
    pub fn cell_h(self) -> i32 {
        if self.lucida() { LUCIDA_H } else { CELL_H }
    }
}

/// 98's notepad pictures, 16x16 then 32x32, R G B A: icon group 1 (4-bit) and group 2 (8-bit).
const PROGRAM: &[u8] = crate::art::bytes("notepad/program", crate::art::Look::Win98);
const WINDOW: &[u8] = crate::art::bytes("notepad/window", crate::art::Look::Win98);
/// 95's own (4-bit): group 1 the cyan notepad, group 2 the page of text its caption shows.
const PROGRAM_95: &[u8] = crate::art::bytes("notepad/program-95", crate::art::Look::Win95);
const WINDOW_95: &[u8] = crate::art::bytes("notepad/window-95", crate::art::Look::Win95);

/// Notepad's picture at 16 or 32 for its file, the Start menu and Quick Search (group 1): 98's.
pub fn icon(size: i32) -> crate::fb::Icon {
    icon_from(PROGRAM, size)
}

/// The window's caption and taskbar button (group 2's 8-bit pictures, as 98's caption shows): 98's.
pub fn window_icon(size: i32) -> crate::fb::Icon {
    icon_from(WINDOW, size)
}

/// The program's picture in the look `era` (95's own cyan notepad; 98's elsewhere: 2000's is the same).
pub fn icon_in(era: crate::theme::Era, size: i32) -> crate::fb::Icon {
    icon_from(if era == crate::theme::Era::Win95 { PROGRAM_95 } else { PROGRAM }, size)
}

/// The caption's picture in the look `era` (95's page of text; 98's elsewhere).
pub fn window_icon_in(era: crate::theme::Era, size: i32) -> crate::fb::Icon {
    icon_from(if era == crate::theme::Era::Win95 { WINDOW_95 } else { WINDOW }, size)
}

fn icon_from(data: &[u8], size: i32) -> crate::fb::Icon {
    const SMALL: usize = 16 * 16 * 4;
    let (width, rgba) = if size == 32 { (32, &data[SMALL..]) } else { (16, &data[..SMALL]) };
    let pixels = rgba.as_chunks::<4>().0.iter().map(|&[r, g, b, a]| u32::from_be_bytes([a, r, g, b])).collect();
    crate::fb::Icon { width, height: width, pixels }
}

/// The face's name among the stored letters.
pub const FACE: &str = "Fixedsys";
/// One cell: 8 pixels wide, 15 high (every letter of Fixedsys).
pub const CELL_W: i32 = 8;
pub const CELL_H: i32 = 15;
/// 2000's and XP's face (Format > Font shows "Lucida Console / Regular / 10") and its cell's height:
/// 8 x 13, baseline 10 rows down (the survey, section 2).
pub const LUCIDA: &str = "Lucida Console";
pub const LUCIDA_H: i32 = 13;

/// The largest file Notepad opens: a safety net against something absurd, not a design limit (98's
/// own limit was about 50 KB; the text here is kept in blocks and nothing per key grows with the
/// file: decisions.md, "Notepad").
pub const MAX_FILE: u64 = 512 * 1024 * 1024;

/// 98's message for a file over the limit (its string 18, the file's whole path in it).
pub fn too_large(path: &str) -> String {
    format!("The {path} file is too large for Notepad.\n\nUse another editor to edit the file.")
}

/// 98's "Cannot find" message (string 16).
pub fn cannot_find(what: &str) -> String {
    format!("Cannot find \"{what}\"")
}
