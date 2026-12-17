//! The core's side of the way into `bevel_art`, where Windows' own pictures, sounds and logos are
//! kept. Each lookup runs while the core is compiled (`const`), so a picture that
//! is not there stops the build, and the pictures end up inside the programs as before.
//!
//! Look pictures up only in `const` and `static` items, `const { }` blocks and `const fn`s: a
//! lookup while the program runs would put every picture of bevel-art into every program (about
//! 1.6 MB each; `art/tests/one_place.rs` checks).
//!
//! Without the `generic-art` feature (lot 8, the Frutivia-only Linux build) bevel-art is not
//! linked at all: the same lookups exist with the same types, but every one comes back empty.
//! A build like that paints no generic look — the flavor it ships draws everything by code —
//! so the empty answers are never drawn; they only let the core compile without the art.

#[cfg(feature = "generic-art")]
mod imp {
    pub(crate) use crate::art_file::Pic;
    pub(crate) use bevel_art::seven_theme::{
        CAPTION_ADVANCES, CAPTION_CLOSE, CHECK_BOX, DROP_LIST, PUSH_BUTTON, RADIO_BUTTON,
    };
    pub(crate) use bevel_art::{Caption, Depth, Look, Place, Rows};
    use bevel_art::Art;

    /// The look to name for a picture every look had alike (any look finds it).
    pub(crate) const ANY: Look = Look::Win95;

    const fn find(what: &str, look: Look, depth: Depth) -> Art {
        match bevel_art::get(what, look, depth) {
            Some(art) => art,
            None => panic!("a picture missing from bevel-art"),
        }
    }

    /// A file's bytes (True Color).
    pub(crate) const fn bytes(what: &str, look: Look) -> &'static [u8] {
        bytes_at(what, look, Depth::TrueColor)
    }

    /// A file's bytes at `depth`. Not for a picture of the shared art file (`bevel_art::IN_FILE`):
    /// its bytes are not inside the program (`pic`).
    pub(crate) const fn bytes_at(what: &str, look: Look, depth: Depth) -> &'static [u8] {
        if bevel_art::file_place(what, look, depth).is_some() {
            panic!("this picture is kept in the shared art file (bevel95.dat): look it up with art::pic");
        }
        match find(what, look, depth) {
            Art::Bytes(b) => b,
            _ => panic!("not a file in bevel-art"),
        }
    }

    /// A file's picture (True Color), wherever it is kept: in the shared art file when the table
    /// says so (`bevel_art::IN_FILE`), else inside the program (`art_file::Pic`).
    pub(crate) const fn pic(what: &str, look: Look) -> Pic {
        pic_at(what, look, Depth::TrueColor)
    }

    /// `pic` at `depth`.
    pub(crate) const fn pic_at(what: &str, look: Look, depth: Depth) -> Pic {
        match bevel_art::file_place(what, look, depth) {
            Some((place, len)) => Pic::in_file(place, len),
            None => Pic::here(bytes_at(what, look, depth)),
        }
    }

    /// `pic` of a file that must be exactly `N` bytes long (checked while the program is built).
    pub(crate) const fn pic_exactly<const N: usize>(what: &str, look: Look) -> Pic {
        let p = pic(what, look);
        assert!(p.len() == N, "a file in bevel-art of another size");
        p
    }

    /// A file's bytes, which must be exactly `N` of them.
    pub(crate) const fn exactly<const N: usize>(what: &str, look: Look) -> &'static [u8; N] {
        let b = bytes(what, look);
        assert!(b.len() == N, "a file in bevel-art of another size");
        match b.first_chunk::<N>() {
            Some(a) => a,
            None => panic!("a file in bevel-art of another size"),
        }
    }

    /// A picture written as text (True Color).
    pub(crate) const fn rows(what: &str, look: Look) -> &'static Rows {
        rows_at(what, look, Depth::TrueColor)
    }

    /// A picture written as text, at `depth`.
    pub(crate) const fn rows_at(what: &str, look: Look, depth: Depth) -> &'static Rows {
        match find(what, look, depth) {
            Art::Rows(r) => r,
            _ => panic!("not a picture written as text in bevel-art"),
        }
    }

    /// Colors (a palette, or one color).
    pub(crate) const fn colors(what: &str, look: Look) -> &'static [u32] {
        match find(what, look, Depth::TrueColor) {
            Art::Colors(c) => c,
            _ => panic!("not colors in bevel-art"),
        }
    }

    /// A file of text.
    pub(crate) const fn text(what: &str, look: Look) -> &'static str {
        match find(what, look, Depth::TrueColor) {
            Art::Text(t) => t,
            _ => panic!("not text in bevel-art"),
        }
    }

    /// Captions cut as pixels.
    pub(crate) const fn captions(what: &str, look: Look) -> &'static [Caption] {
        match find(what, look, Depth::TrueColor) {
            Art::Captions(c) => c,
            _ => panic!("not captions in bevel-art"),
        }
    }

    /// The places of a sheet's pictures.
    pub(crate) const fn places(what: &str, look: Look) -> &'static [Place] {
        places_at(what, look, Depth::TrueColor)
    }

    /// The places of a sheet's pictures at `depth`.
    pub(crate) const fn places_at(what: &str, look: Look, depth: Depth) -> &'static [Place] {
        match find(what, look, depth) {
            Art::Places(p) => p,
            _ => panic!("not a sheet's places in bevel-art"),
        }
    }
}

#[cfg(not(feature = "generic-art"))]
#[allow(dead_code)] // the whole lookup surface, kept for the core's sake
mod imp {
    pub(crate) use crate::art_file::Pic;

    /// The Windows a picture was taken from (`bevel_art::Look`'s shape, kept so
    /// the core compiles unchanged; no picture stands behind any of them here).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Look {
        Win95,
        Win98,
        Win2000,
        WinXp,
        Win7,
        Vista,
        Win31,
    }

    /// The screen it was taken from (`bevel_art::Depth`'s shape).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Depth {
        TrueColor,
        Sixteen,
        TwoFiftySix,
    }

    /// A picture written as text (`bevel_art::Rows`' shape); empty here.
    #[derive(Debug)]
    pub struct Rows {
        pub w: i32,
        pub h: i32,
        pub palette: &'static [(u8, u32)],
        pub rows: &'static [&'static str],
    }

    /// A caption cut as pixels (`bevel_art::Caption`'s shape).
    pub type Caption = (i32, i32, &'static [&'static str]);

    /// Where one picture lies in a sheet of pictures (`bevel_art::Place`'s shape).
    pub type Place = (&'static str, usize, i32, i32);

    pub(crate) const ANY: Look = Look::Win95;

    /// The 7 theme's measured timings and caption advances live in bevel-art
    /// too; empty here, like every other lookup in this build.
    pub(crate) const CAPTION_ADVANCES: [u16; 224] = [0; 224];
    pub(crate) const CAPTION_CLOSE: &[&[u16]] = &[];
    pub(crate) const CHECK_BOX: &[&[u16]] = &[];
    pub(crate) const DROP_LIST: &[&[u16]] = &[];
    pub(crate) const PUSH_BUTTON: &[&[u16]] = &[];
    pub(crate) const RADIO_BUTTON: &[&[u16]] = &[];

    const EMPTY_ROWS: Rows = Rows { w: 0, h: 0, palette: &[], rows: &[] };

    pub(crate) const fn bytes(_what: &str, _look: Look) -> &'static [u8] {
        &[]
    }

    pub(crate) const fn bytes_at(_what: &str, _look: Look, _depth: Depth) -> &'static [u8] {
        &[]
    }

    pub(crate) const fn pic(_what: &str, _look: Look) -> Pic {
        Pic::here(&[])
    }

    pub(crate) const fn pic_at(_what: &str, _look: Look, _depth: Depth) -> Pic {
        Pic::here(&[])
    }

    /// The size is kept (zero bytes of it) so a caller that slices by it stays
    /// in bounds; the picture itself is not in this build.
    pub(crate) const fn pic_exactly<const N: usize>(_what: &str, _look: Look) -> Pic {
        Pic::here(&[0; N])
    }

    pub(crate) const fn exactly<const N: usize>(_what: &str, _look: Look) -> &'static [u8; N] {
        &[0; N]
    }

    pub(crate) const fn rows(_what: &str, _look: Look) -> &'static Rows {
        &EMPTY_ROWS
    }

    pub(crate) const fn rows_at(_what: &str, _look: Look, _depth: Depth) -> &'static Rows {
        &EMPTY_ROWS
    }

    pub(crate) const fn colors(_what: &str, _look: Look) -> &'static [u32] {
        &[]
    }

    pub(crate) const fn text(_what: &str, _look: Look) -> &'static str {
        ""
    }

    pub(crate) const fn captions(_what: &str, _look: Look) -> &'static [Caption] {
        &[]
    }

    pub(crate) const fn places(_what: &str, _look: Look) -> &'static [Place] {
        &[]
    }

    pub(crate) const fn places_at(_what: &str, _look: Look, _depth: Depth) -> &'static [Place] {
        &[]
    }
}

pub(crate) use imp::*;
