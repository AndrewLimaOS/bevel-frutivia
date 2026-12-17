//! What every program expects of Bevel95's shared art file (`src/art_file`): the fingerprint of
//! its contents and the number of its pictures, worked out from bevel-art while the core is built,
//! with the same layout code the file is made with (`src/art_file/format.rs`). A program built
//! from other pictures expects another file, and says so instead of drawing the wrong ones.

use std::path::PathBuf;

#[path = "src/art_file/format.rs"]
#[allow(dead_code)]
mod format;

fn main() {
    // Run again when the layout changes; bevel-art changing rebuilds (and so reruns) this script.
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/art_file/format.rs");
    // Without `generic-art` (the Frutivia-only build) there is no art file to
    // expect: the fingerprint of nothing, no pictures, and bevel-art is not
    // even linked into this script.
    #[cfg(feature = "generic-art")]
    let pictures: Vec<&[u8]> = bevel_art::file_entries()
        .map(|e| match e.art {
            bevel_art::Art::Bytes(b) => b,
            _ => panic!("the art file holds only files: {}", e.what),
        })
        .collect();
    #[cfg(not(feature = "generic-art"))]
    let pictures: Vec<&[u8]> = Vec::new();
    let contents = format::contents(&pictures);
    let fingerprint = format::fingerprint(&contents);
    let len = (format::HEADER + contents.len()) as u64;
    let count = pictures.len();
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("art_file_expected.rs");
    let text = format!(
        "/// The fingerprint (XXH64) of the art file's contents this program was built for.\n\
         pub const FINGERPRINT: u64 = 0x{fingerprint:016x};\n\
         /// How many pictures that file holds.\n\
         pub const COUNT: u32 = {count};\n\
         /// The whole file's length in bytes (its header and contents).\n\
         pub const LEN: u64 = {len};\n\
         /// The same three facts as text in the program's file, between two NULs, for the maker and\n\
         /// the pack to read out of the bar that was built (`expected_in`).\n\
         pub static MARK: &str = \"\\0{mark}{fingerprint:016x} {len} {count}\\0\";\n",
        mark = format::MARK_START
    );
    std::fs::write(&out, text).expect("the expected art file's facts are written");
}
