//! A box for a secret the person types (a Wi-Fi key), which passes through Bevel95 and is never
//! kept: unlike `edit::Edit` it has no Undo, cannot be cloned, never cuts or copies (hidden or
//! not), and holds its letters in one buffer reserved up front for its whole limit (so typing never
//! moves them and leaves a copy behind), which is wiped, spare room included, when it is dropped
//! or handed over (`take`). Hidden, it is painted from its length only. It is never logged.
//!
//! shortcut: no selection but the whole text (Ctrl+A); upgrade if a secret box ever needs more.

use crate::fb::{Framebuffer, Rect};
use crate::kit::{Key, Mods};
use crate::text::Font;

/// The dot a hidden letter shows as (Windows 7's password box: one a letter).
const DOT: &str = "\u{25CF}";
const VK_BACK: u16 = 0x08;

/// A secret being typed: at most `limit` letters, the caret after `caret` bytes, `all` when the
/// whole text is selected.
pub struct Secret {
    text: String,
    limit: usize,
    caret: usize,
    all: bool,
}

impl Secret {
    /// An empty box for at most `limit` letters, its buffer reserved for all of them.
    pub fn new(limit: usize) -> Secret {
        Secret { text: String::with_capacity(limit * 4), limit, caret: 0, all: false }
    }

    /// How many letters it holds.
    pub fn len(&self) -> usize {
        self.text.chars().count()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// The secret itself, to hand over (never to log, copy or keep).
    pub fn expose(&self) -> &str {
        &self.text
    }

    /// Moves the secret out (its buffer, not a copy), leaving the box empty.
    pub fn take(&mut self) -> Secret {
        std::mem::replace(self, Secret::new(self.limit))
    }

    /// Selects the whole text (Ctrl+A, or the box taking the focus).
    pub fn select_all(&mut self) {
        self.all = !self.text.is_empty();
        self.caret = self.text.len();
    }

    /// Types `ch` at the caret, over the selection; false when refused (anything but printable
    /// ASCII, the box full). A Wi-Fi key is printable ASCII (WPA's passphrase: 32 to 126; a
    /// hexadecimal key; WEP's ASCII key): so no letter of it ever needs a picture from Windows'
    /// fonts (`text::extra`, which keeps every character it fetched for the program's life).
    pub fn type_char(&mut self, ch: char) -> bool {
        if !(' '..='~').contains(&ch) {
            return false;
        }
        if self.all {
            self.clear();
        }
        if self.len() >= self.limit {
            return false;
        }
        self.text.insert(self.caret, ch);
        self.caret += ch.len_utf8();
        true
    }

    /// Pastes `text` (its control characters left out) as typed, up to the limit.
    pub fn paste(&mut self, text: &str) {
        for ch in text.chars().filter(|c| !c.is_control()) {
            if !self.type_char(ch) {
                break;
            }
        }
    }

    /// A key on the box: the caret keys, Backspace, Delete and Ctrl+A. Cut, Copy and Undo do
    /// nothing. True when the key was the box's.
    pub fn key(&mut self, key: Key, mods: Mods) -> bool {
        let before = self.text[..self.caret].chars().next_back().map_or(0, char::len_utf8);
        let after = self.text[self.caret..].chars().next().map_or(0, char::len_utf8);
        match key {
            Key::Left if self.all => self.caret = 0,
            Key::Right if self.all => self.caret = self.text.len(),
            Key::Left => self.caret -= before,
            Key::Right => self.caret += after,
            Key::Home => self.caret = 0,
            Key::End => self.caret = self.text.len(),
            Key::Delete | Key::Other(VK_BACK) if self.all => self.clear(),
            Key::Delete => {
                drop(self.text.drain(self.caret..self.caret + after));
                self.scrub_spare();
            }
            Key::Other(VK_BACK) => {
                self.caret -= before;
                drop(self.text.drain(self.caret..self.caret + before));
                self.scrub_spare();
            }
            Key::Other(k) if mods.ctrl && k == u16::from(b'A') => {
                self.select_all();
                return true;
            }
            // Cut, Copy, Paste, Undo, Redo: swallowed (nothing goes to or comes from the
            // clipboard: a copy there would be one more the program could not wipe).
            Key::Other(k) if mods.ctrl && b"XCVZY".iter().any(|&c| u16::from(c) == k) => return true,
            _ => return false,
        }
        self.all = false;
        true
    }

    /// Empties the box (the letters' bytes are overwritten, not only forgotten).
    fn clear(&mut self) {
        wipe(&mut self.text);
        (self.caret, self.all) = (0, false);
    }

    /// Overwrites the buffer's spare room (where a deleted letter's byte was left), in place.
    fn scrub_spare(&mut self) {
        let mut bytes = std::mem::take(&mut self.text).into_bytes();
        let len = bytes.len();
        bytes.resize(bytes.capacity(), 0);
        overwrite(&mut bytes[len..]);
        bytes.truncate(len);
        // (The letters left are printable ASCII: always a string again.)
        self.text = String::from_utf8(bytes).unwrap_or_default();
    }

    /// Paints the box's text in `field` (its inside) from row `y`: dots when `hidden` (from its
    /// length only), the caret while `caret_on`, the whole text in `select` colours when selected.
    /// Scrolled left so the caret shows.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, fb: &mut Framebuffer, font: &Font, field: Rect, y: i32, hidden: bool, caret_on: bool, ink: u32, select: (u32, u32)) {
        let before = self.text[..self.caret].chars().count();
        let (dots, to_caret) = (DOT.repeat(self.len()), DOT.repeat(before));
        let (text, head) = if hidden { (dots.as_str(), to_caret.as_str()) } else { (self.text.as_str(), &self.text[..self.caret]) };
        let caret = font.measure(head);
        let x = -(caret - field.w + 1).max(0);
        // Drawn in a line of the field's size, so nothing shows outside it.
        let mut line = Framebuffer::new(field.w, font.height, 0);
        line.blit_part(fb, Rect::new(field.x, y, field.w, font.height), 0, 0);
        let color = if self.all {
            line.fill(Rect::new(x, 0, font.measure(text), font.height), select.0);
            select.1
        } else {
            ink
        };
        font.draw(&mut line, x, 0, text, color);
        if caret_on && !self.all {
            line.fill(Rect::new(x + caret, 0, 1, font.height), ink);
        }
        fb.blit(&line, field.x, y);
        // The line held the key's letters when shown: overwritten before it goes, through the
        // platform's wipe as the key's own buffer is.
        if !hidden {
            overwrite_words(&mut line.pixels);
        }
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        wipe(&mut self.text);
    }
}

/// Overwrites `text`'s whole buffer, its spare room too (what was typed and deleted lies there),
/// with zeros, and leaves it empty, in the same buffer.
pub fn wipe(text: &mut String) {
    let mut bytes = zeroed(std::mem::take(text));
    bytes.clear();
    *text = String::from_utf8(bytes).unwrap_or_default();
}

/// `text`'s buffer, all of it zeros (as long as its capacity).
fn zeroed(text: String) -> Vec<u8> {
    let mut bytes = text.into_bytes();
    let room = bytes.capacity();
    bytes.resize(room, 0);
    overwrite(&mut bytes);
    bytes
}

/// The program's way to overwrite memory that held a secret so that the compiler keeps the writes
/// (`set_wiper`: the platform's volatile writes and fence; the core forbids `unsafe`), for bytes
/// (a key's buffer) and for words (a picture's pixels that showed the key).
struct Wipers {
    bytes: fn(&mut [u8]),
    words: fn(&mut [u32]),
}

static WIPER: std::sync::OnceLock<Wipers> = std::sync::OnceLock::new();

/// Gives the core the platform's wipe (volatile writes, then a compiler fence) in its two forms,
/// over bytes and over words (the same wipe of the words' bytes), used for every secret's buffer
/// and every line painted with a shown key from then on. Set once; later calls change nothing.
pub fn set_wiper(bytes: fn(&mut [u8]), words: fn(&mut [u32])) {
    let _ = WIPER.set(Wipers { bytes, words });
}

/// Overwrites `bytes` with zeros: through the platform's wipe when it gave one (a guaranteed
/// write), else as far as safe Rust can (the zeros seen as read: not guaranteed, the tests' case).
fn overwrite(bytes: &mut [u8]) {
    match WIPER.get() {
        Some(w) => (w.bytes)(bytes),
        None => {
            bytes.fill(0);
            std::hint::black_box(&mut *bytes);
        }
    }
}

/// `overwrite` for words (pixels).
fn overwrite_words(words: &mut [u32]) {
    match WIPER.get() {
        Some(w) => (w.words)(words),
        None => {
            words.fill(0);
            std::hint::black_box(&mut *words);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods { shift: false, ctrl: false };
    const CTRL: Mods = Mods { shift: false, ctrl: true };

    fn typed(s: &mut Secret, text: &str) {
        for ch in text.chars() {
            s.type_char(ch);
        }
    }

    #[test]
    fn typing_editing_and_the_limit() {
        let mut s = Secret::new(5);
        typed(&mut s, "abcdefg");
        assert_eq!(s.expose(), "abcde");
        s.key(Key::Left, NONE);
        s.key(Key::Other(VK_BACK), NONE);
        assert_eq!(s.expose(), "abce");
        s.key(Key::Home, NONE);
        s.key(Key::Delete, NONE);
        assert_eq!(s.expose(), "bce");
        // Printable ASCII only (a Wi-Fi key's letters).
        assert!(!s.type_char('é'));
        s.type_char('~');
        assert_eq!((s.expose(), s.len()), ("~bce", 4));
        assert!(!s.type_char('\t'));
        s.key(Key::Other(u16::from(b'A')), CTRL);
        s.type_char('z');
        assert_eq!(s.expose(), "z");
        s.paste("1\r\n2345678");
        assert_eq!(s.expose(), "z1234");
    }

    #[test]
    fn its_buffer_never_moves_nor_grows() {
        let mut s = Secret::new(63);
        let (at, room) = (s.text.as_ptr(), s.text.capacity());
        typed(&mut s, &"W".repeat(70));
        assert_eq!((s.len(), s.text.as_ptr(), s.text.capacity()), (63, at, room));
    }

    #[test]
    fn cut_copy_and_undo_do_nothing() {
        let mut s = Secret::new(63);
        typed(&mut s, "key");
        s.select_all();
        for &k in b"XCZY" {
            assert!(s.key(Key::Other(u16::from(k)), CTRL));
            assert_eq!(s.expose(), "key");
        }
    }

    #[test]
    fn taking_it_moves_the_buffer_and_empties_the_box() {
        let mut s = Secret::new(63);
        typed(&mut s, "secret");
        let at = s.text.as_ptr();
        let key = s.take();
        assert_eq!((key.expose(), key.text.as_ptr()), ("secret", at));
        assert!(s.is_empty());
        assert_ne!(s.text.as_ptr(), at);
    }

    #[test]
    fn a_wipe_zeroes_the_whole_buffer_in_place() {
        let mut text = String::with_capacity(16);
        text.push_str("hunter2");
        text.truncate(3);
        let at = text.as_ptr();
        let bytes = zeroed(text);
        assert_eq!((bytes.as_ptr(), bytes.len()), (at, bytes.capacity()));
        assert!(bytes.len() >= 16 && bytes.iter().all(|&b| b == 0));
        let mut text = String::from_utf8(bytes).unwrap();
        text.clear();
        wipe(&mut text);
        assert_eq!((text.len(), text.as_ptr()), (0, at));
    }

    /// Once the platform gave its wipe, the line a shown key was painted in goes through it (as the
    /// key's own buffer does), and is zeros after; a hidden key's line held only dots.
    #[test]
    fn a_shown_keys_line_goes_through_the_installed_wipe() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static WORDS: AtomicUsize = AtomicUsize::new(0);
        static LAST_ZERO: AtomicUsize = AtomicUsize::new(0);
        fn bytes(b: &mut [u8]) {
            b.fill(0);
        }
        fn words(w: &mut [u32]) {
            w.fill(0);
            WORDS.fetch_add(1, Ordering::SeqCst);
            LAST_ZERO.store(usize::from(w.iter().all(|&p| p == 0)), Ordering::SeqCst);
        }
        set_wiper(bytes, words);
        let font = crate::text::tahoma_cleartype(false);
        let mut s = Secret::new(63);
        typed(&mut s, "made-up");
        let mut fb = Framebuffer::new(60, 20, 0xFFFF_FFFF);
        let before = WORDS.load(Ordering::SeqCst);
        s.paint(&mut fb, font, Rect::new(5, 0, 50, 20), 2, false, false, 0xFF00_0000, (0xFF33_99FF, 0xFFFF_FFFF));
        assert_eq!((WORDS.load(Ordering::SeqCst) - before, LAST_ZERO.load(Ordering::SeqCst)), (1, 1));
        s.paint(&mut fb, font, Rect::new(5, 0, 50, 20), 2, true, false, 0xFF00_0000, (0xFF33_99FF, 0xFFFF_FFFF));
        assert_eq!(WORDS.load(Ordering::SeqCst) - before, 1, "hidden: dots only, nothing to wipe");
    }

    #[test]
    fn hidden_it_paints_dots_only() {
        let font = crate::text::tahoma_cleartype(false);
        let mut s = Secret::new(63);
        typed(&mut s, "WWWW");
        let mut shown = Framebuffer::new(60, 20, 0xFFFF_FFFF);
        s.paint(&mut shown, font, Rect::new(5, 0, 50, 20), 2, true, false, 0xFF00_0000, (0xFF33_99FF, 0xFFFF_FFFF));
        let mut dots = Secret::new(63);
        typed(&mut dots, "iiii");
        let mut other = Framebuffer::new(60, 20, 0xFFFF_FFFF);
        dots.paint(&mut other, font, Rect::new(5, 0, 50, 20), 2, true, false, 0xFF00_0000, (0xFF33_99FF, 0xFFFF_FFFF));
        assert_eq!(shown.pixels, other.pixels, "as many dots, whatever the letters");
        assert!((0..5).all(|x| shown.get(x, 5) == 0xFFFF_FFFF), "nothing outside the field");
    }
}
