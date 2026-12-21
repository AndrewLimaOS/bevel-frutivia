//! The mouse pointers a window asks for (`bevel_core::kit::Pointer`): the era asset
//! pack's own cursor where the person's pack holds one (their medium's .cur,
//! fingerprint verified against its manifest before use, made in memory for our
//! own windows only -- no system cursor is ever touched), else Windows' own where
//! today's Windows still has the shape (the I-beam, the hand, the two-sided arrow,
//! the header control's divider pointer in comctl32), and Windows 95 Explorer's
//! split pointer made from its measured pixels. Each is made once per thread and
//! kept (never destroyed: shared or for the program's life).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ptr::null_mut;

use bevel_core::era_assets::{self as pack, PackEra};
use bevel_core::kit::{CursorPixel, Pointer, PointerArt, SPLIT95};
use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateCursor, CreateIconFromResourceEx, GetSystemMetrics, HCURSOR, IDC_HAND, IDC_IBEAM, IDC_SIZEWE, IMAGE_CURSOR,
    LR_DEFAULTCOLOR, LoadCursorW,
    LoadImageW, SM_CXCURSOR, SetCursor,
};

use crate::log::log_win32;

/// comctl32's own pointer for a header's divider (its resource 106, the same shape since
/// Windows 95).
const HEADER_DIVIDER: u16 = 106;

thread_local! {
    static MADE: RefCell<HashMap<(Pointer, i32), HCURSOR>> = RefCell::new(HashMap::new());
    /// The pack's cursors, by era and shape (null: the pack has none, asked once).
    static PACK_MADE: RefCell<HashMap<(PackEra, Pointer), HCURSOR>> = RefCell::new(HashMap::new());
}

/// Shows `pointer`; false for the arrow (the window class's own is left to Windows).
pub fn show(pointer: Pointer) -> bool {
    show_at(pointer, 4)
}

/// Shows `pointer` for a window drawn at `quarters`/4 of 1x (a `Pointer::Square` follows the
/// window's size; every other pointer is as big as Windows draws its own).
pub fn show_at(pointer: Pointer, quarters: i32) -> bool {
    show_at_era(pointer, quarters, None)
}

/// `show_at` for a window of `era`'s look: the era pack's cursor for the shape
/// where the pack holds one (the arrow included -- the era's own arrow over our
/// windows), else the neutral/system shape `show_at` shows.
pub fn show_at_era(pointer: Pointer, quarters: i32, era: Option<PackEra>) -> bool {
    if let Some(era) = era
        && let Some(cursor) = pack_cursor(era, pointer)
    {
        // SAFETY: a cursor made above, for this window only.
        unsafe { SetCursor(cursor) };
        return true;
    }
    if pointer == Pointer::Arrow {
        return false;
    }
    // Only a square depends on the window's size; the others are kept once.
    let key = (pointer, if matches!(pointer, Pointer::Square(_)) { quarters } else { 0 });
    let made = MADE.with(|m| m.borrow().get(&key).copied());
    let cursor = made.unwrap_or_else(|| {
        let c = make(pointer, quarters);
        MADE.with(|m| m.borrow_mut().insert(key, c));
        c
    });
    if cursor.is_null() {
        return false;
    }
    // SAFETY: a cursor made or loaded above.
    unsafe { SetCursor(cursor) };
    true
}

/// The pack cursor for `pointer` in `era`, made once and kept: the manifest
/// names and pins the .cur, its SHA-256 is verified on the bytes, and the
/// cursor is created in memory from those verified bytes. Animated (.ani)
/// pack cursors are not wired here; the shapes asked for are the still ones.
fn pack_cursor(era: PackEra, pointer: Pointer) -> Option<HCURSOR> {
    let name = match pointer {
        Pointer::Arrow => pack::CURSOR_NORMAL,
        Pointer::Text => pack::CURSOR_TEXT,
        Pointer::Hand => pack::CURSOR_LINK,
        Pointer::SizeWE => pack::CURSOR_HORIZONTAL,
        _ => return None,
    };
    if let Some(made) = PACK_MADE.with(|m| m.borrow().get(&(era, pointer)).copied()) {
        return (!made.is_null()).then_some(made);
    }
    let made = make_pack_cursor(era, name).unwrap_or_else(null_mut);
    PACK_MADE.with(|m| m.borrow_mut().insert((era, pointer), made));
    (!made.is_null()).then_some(made)
}

fn make_pack_cursor(era: PackEra, name: &str) -> Option<HCURSOR> {
    let dir = crate::log::data_dir().join("assets").join(era.dir());
    if dir.join("disabled").is_file() {
        return None; // switched off in Add ISOs (unticked)
    }
    let text = std::fs::read_to_string(dir.join("manifest.txt")).ok()?;
    let (manifest, _warnings) = pack::parse_manifest(&text);
    let (file, want) = (manifest.file(name)?, manifest.sha256(name)?);
    let bytes = std::fs::read(dir.join(file)).ok()?;
    if bytes.len() > 1024 * 1024 || bevel_core::package::sha256(&bytes) != want {
        return None;
    }
    let side = 32 * factor();
    let (resource, _hot) = pack::cursor_resource(&bytes, side)?;
    // SAFETY: the verified cursor resource bits in memory, of the length given.
    let cursor = unsafe {
        CreateIconFromResourceEx(resource.as_ptr(), resource.len() as u32, 0, 0x0003_0000, side, side, LR_DEFAULTCOLOR)
    };
    if cursor.is_null() {
        log_win32("CreateIconFromResourceEx (the era pack's cursor)");
        None
    } else {
        Some(cursor)
    }
}

/// How many times the measured pixels are drawn: as big as Windows draws its own pointers.
fn factor() -> i32 {
    // SAFETY: a plain query.
    let size = unsafe { GetSystemMetrics(SM_CXCURSOR) };
    ((size + 16) / 32).max(1)
}

fn make(pointer: Pointer, quarters: i32) -> HCURSOR {
    // SAFETY: shared system cursors; comctl32 opened as a resource file only; CreateCursor gets
    // two planes of the size given.
    unsafe {
        let c = match pointer {
            Pointer::Arrow => return null_mut(),
            Pointer::Text => LoadCursorW(null_mut(), IDC_IBEAM),
            Pointer::Hand => LoadCursorW(null_mut(), IDC_HAND),
            Pointer::SizeWE => LoadCursorW(null_mut(), IDC_SIZEWE),
            Pointer::HeaderDivider => {
                let name: Vec<u16> = "comctl32.dll\0".encode_utf16().collect();
                let module = LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE);
                let size = 32 * factor();
                let c = if module.is_null() {
                    null_mut()
                } else {
                    LoadImageW(module, HEADER_DIVIDER as usize as *const u16, IMAGE_CURSOR, size, size, LR_DEFAULTCOLOR)
                };
                // Without comctl32's pointer: the two-sided arrow.
                if c.is_null() {
                    log_win32("LoadImageW (comctl32's header divider pointer)");
                    LoadCursorW(null_mut(), IDC_SIZEWE)
                } else {
                    c
                }
            }
            Pointer::Split95 => from_art(&SPLIT95),
            Pointer::Drawn(art) => {
                let k = factor();
                let (w, h) = art.size();
                planes(w * k, h * k, (art.hot.0 * k + k / 2, art.hot.1 * k + k / 2), |x, y| art.pixel(x / k, y / k))
            }
            Pointer::Square(n) => {
                let side = ((n.max(1) * quarters + 2) / 4).max(2);
                planes(side, side, (side / 2, side / 2), |x, y| {
                    if x >= side || y >= side {
                        CursorPixel::Clear
                    } else if x == 0 || y == 0 || x == side - 1 || y == side - 1 {
                        CursorPixel::Invert
                    } else {
                        CursorPixel::Clear
                    }
                })
            }
        };
        if c.is_null() {
            log_win32("a mouse pointer");
        }
        c
    }
}

/// A pointer `w` x `h` with its hot spot, each pixel black, white, see-through or inverted.
fn planes(w: i32, h: i32, hot: (i32, i32), pixel: impl Fn(i32, i32) -> CursorPixel) -> HCURSOR {
    let side = ((w.max(h) + 31) / 32 * 32).max(32);
    let row_bytes = (side / 8) as usize;
    // AND 1 + XOR 0: see-through; AND 1 + XOR 1: inverted; AND 0: XOR 0 black, 1 white.
    let mut and = vec![0xFFu8; row_bytes * side as usize];
    let mut xor = vec![0u8; row_bytes * side as usize];
    for y in 0..side {
        for x in 0..side {
            let at = y as usize * row_bytes + (x / 8) as usize;
            let bit = 0x80u8 >> (x % 8);
            match pixel(x, y) {
                CursorPixel::Clear => {}
                CursorPixel::Invert => xor[at] |= bit,
                CursorPixel::Black => and[at] &= !bit,
                CursorPixel::White => {
                    and[at] &= !bit;
                    xor[at] |= bit;
                }
            }
        }
    }
    // SAFETY: two planes of side × side bits each.
    unsafe { CreateCursor(null_mut(), hot.0.min(side - 1), hot.1.min(side - 1), side, side, and.as_ptr().cast(), xor.as_ptr().cast()) }
}

/// A black-and-white pointer from measured pixels, each drawn `factor()` times as big.
fn from_art(art: &PointerArt) -> HCURSOR {
    let k = factor();
    let (w, h) = art.size();
    // Cursor planes are 32 pixels wide at least here, a multiple of 16 (word-aligned rows).
    let side = ((w.max(h) * k + 31) / 32 * 32).max(32);
    let row_bytes = (side / 8) as usize;
    // AND plane: 1 = see-through; XOR plane: 1 = white (with AND 0), 0 = black.
    let mut and = vec![0xFFu8; row_bytes * side as usize];
    let mut xor = vec![0u8; row_bytes * side as usize];
    for y in 0..side {
        for x in 0..side {
            let Some(black) = art.pixel(x / k, y / k) else { continue };
            let at = y as usize * row_bytes + (x / 8) as usize;
            let bit = 0x80u8 >> (x % 8);
            and[at] &= !bit;
            if !black {
                xor[at] |= bit;
            }
        }
    }
    let (hx, hy) = art.hot;
    // SAFETY: two planes of side × side bits each.
    unsafe { CreateCursor(null_mut(), hx * k + k / 2, hy * k + k / 2, side, side, and.as_ptr().cast(), xor.as_ptr().cast()) }
}
