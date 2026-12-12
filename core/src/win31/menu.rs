//! Windows 3.1's drop-down and system menus (measured on Program Manager's four menus, its system
//! menu and a minimized program's): white, a 1-pixel black border and a 1-pixel silver shadow right
//! and below; items 18 rows in the System font, the label 16 from the border, the shortcuts in a
//! column of their own; a separator 7 rows with a black line across in the middle; the item under
//! the pointer or the keyboard navy with white letters; a grayed item's letters gray; a check mark
//! VGA.DRV's.

use crate::fb::{Framebuffer, Rect};
use crate::text::Font;

use super::{BLACK, SILVER, Scheme, art, draw_label, draw_rows};

/// One entry of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Item { label: String, shortcut: String, grayed: bool, checked: bool },
    Separator,
}

impl Entry {
    pub fn item(label: &str, shortcut: &str) -> Entry {
        Entry::Item { label: label.to_string(), shortcut: shortcut.to_string(), grayed: false, checked: false }
    }

    pub fn grayed(label: &str, shortcut: &str) -> Entry {
        Entry::Item { label: label.to_string(), shortcut: shortcut.to_string(), grayed: true, checked: false }
    }

    pub fn checked(label: &str, on: bool) -> Entry {
        Entry::Item { label: label.to_string(), shortcut: String::new(), grayed: false, checked: on }
    }

    pub fn is_item(&self) -> bool {
        matches!(self, Entry::Item { .. })
    }

    pub fn enabled(&self) -> bool {
        matches!(self, Entry::Item { grayed: false, .. })
    }
}

/// An item's height.
pub const ITEM_H: i32 = 18;
/// A separator's height.
pub const SEPARATOR_H: i32 = 7;
/// From the border's outside to the label's pen.
pub const LEFT: i32 = 16;
/// From the widest label to the shortcuts' column.
pub const GAP: i32 = 8;
/// From the widest line's end to the border's outside.
pub const RIGHT: i32 = 15;

/// The menu's size with its border (not its shadow, which adds 1 to each).
pub fn size(font: &Font, entries: &[Entry]) -> (i32, i32) {
    let (mut label, mut keys, mut h) = (0, 0, 2);
    for e in entries {
        match e {
            Entry::Item { label: l, shortcut, .. } => {
                label = label.max(super::label_width(font, l));
                if !shortcut.is_empty() {
                    keys = keys.max(font.measure(shortcut));
                }
                h += ITEM_H;
            }
            Entry::Separator => h += SEPARATOR_H,
        }
    }
    let w = LEFT + label + if keys > 0 { GAP + keys } else { 0 } + RIGHT;
    (w, h)
}

/// The column the shortcuts start at, from the border's outside.
fn keys_x(font: &Font, entries: &[Entry]) -> i32 {
    let label = entries
        .iter()
        .filter_map(|e| match e {
            Entry::Item { label, .. } => Some(super::label_width(font, label)),
            Entry::Separator => None,
        })
        .max()
        .unwrap_or(0);
    LEFT + label + GAP
}

/// Each entry's rows, from the menu's top (its border at 0).
pub fn entry_rects(font: &Font, entries: &[Entry]) -> Vec<Rect> {
    let (w, _) = size(font, entries);
    let mut y = 1;
    entries
        .iter()
        .map(|e| {
            let h = if e.is_item() { ITEM_H } else { SEPARATOR_H };
            let r = Rect::new(1, y, w - 2, h);
            y += h;
            r
        })
        .collect()
}

/// The item at (x, y) of a menu whose top left is at the origin.
pub fn hit(font: &Font, entries: &[Entry], x: i32, y: i32) -> Option<usize> {
    entry_rects(font, entries).iter().position(|r| r.contains(x, y)).filter(|&i| entries[i].is_item())
}

/// Paints the menu with its border's top left at (x, y), and its shadow. `hot`: the item shown
/// chosen.
pub fn paint(fb: &mut Framebuffer, x: i32, y: i32, s: &Scheme, font: &Font, entries: &[Entry], hot: Option<usize>) {
    let (w, h) = size(font, entries);
    let r = Rect::new(x, y, w, h);
    fb.fill(r, s.menu);
    super::outline(fb, r, BLACK);
    // The shadow: one silver pixel right and below, from one in.
    fb.vline(r.right(), y + 1, h, SILVER);
    fb.hline(x + 1, r.bottom(), w, SILVER);
    let kx = keys_x(font, entries);
    for (i, (e, er)) in entries.iter().zip(entry_rects(font, entries)).enumerate() {
        let er = Rect::new(er.x + x, er.y + y, er.w, er.h);
        match e {
            Entry::Separator => fb.hline(r.x, er.y + 3, w, BLACK),
            Entry::Item { label, shortcut, grayed, checked } => {
                let on = hot == Some(i);
                if on {
                    fb.fill(er, s.highlight);
                }
                // A grayed entry's letters are silver on 3.1's VGA screen (capture 34: Size,
                // Minimize, Maximize of a minimized Calculator), not the gray of gray text.
                let color = if *grayed {
                    SILVER
                } else if on {
                    s.highlight_text
                } else {
                    s.menu_text
                };
                if *checked {
                    let check = art!("win31/check");
                    // 1 in from the border (capture 04: Save Settings on Exit's check).
                    draw_rows_colored(fb, check, x + 1, er.y + 2, color);
                }
                draw_label(fb, font, x + LEFT, er.y, label, color, true);
                if !shortcut.is_empty() {
                    font.draw(fb, x + kx, er.y, shortcut, color);
                }
            }
        }
    }
    let _ = draw_rows;
}

/// A one-color mark (the check) drawn in `color` where its picture is black.
fn draw_rows_colored(fb: &mut Framebuffer, rows: &crate::art::Rows, x: i32, y: i32, color: u32) {
    for (dy, row) in rows.rows.iter().enumerate() {
        for (dx, ch) in row.bytes().enumerate() {
            if ch == b'k' {
                fb.set(x + dx as i32, y + dy as i32, color);
            }
        }
    }
}

/// A window's system (Control) menu as 3.1 had it (the captures 07, 08 and 34): Restore, Move, Size,
/// Minimize, Maximize, Close, then Switch To... (a top-level window) or Next (a group window). A
/// minimized window's: Move stays, Size and Minimize gray; Maximize gray where the window cannot be
/// maximized (`can_maximize`).
pub fn system_menu(maximized: bool, minimized: bool, child: bool, can_maximize: bool) -> Vec<Entry> {
    let close_key = if child { "Ctrl+F4" } else { "Alt+F4" };
    let mut v = vec![
        if maximized || minimized { Entry::item("&Restore", "") } else { Entry::grayed("&Restore", "") },
        if maximized { Entry::grayed("&Move", "") } else { Entry::item("&Move", "") },
        if minimized || maximized { Entry::grayed("&Size", "") } else { Entry::item("&Size", "") },
        if minimized { Entry::grayed("Mi&nimize", "") } else { Entry::item("Mi&nimize", "") },
        if maximized || !can_maximize { Entry::grayed("Ma&ximize", "") } else { Entry::item("Ma&ximize", "") },
        Entry::Separator,
        Entry::item("&Close", close_key),
    ];
    if child {
        v.extend([Entry::Separator, Entry::item("Nex&t", "Ctrl+F6")]);
    } else {
        v.extend([Entry::Separator, Entry::item("S&witch To...", "Ctrl+Esc")]);
    }
    v
}
