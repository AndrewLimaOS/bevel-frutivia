//! The user's own era asset pack (Athrio's decision, 2026-12-16): everything of an era
//! that can be had without touching a system file — icons, sounds, wallpapers,
//! cursors — comes from the person's own Windows media (their ISOs: 3.1, 95, 98 SE,
//! XP SP3, Vista SP2, 7 SP1), extracted **locally, on their machine**, into a pack
//! beside Bevel95's settings. No Microsoft asset is ever committed to the repository
//! or put in a public ISO; the repository carries the extractor, the manifests and
//! the hashes. Where the pack has nothing, the look falls back to a neutral picture
//! drawn by code from measurements — never a generic AI-made image.
//!
//! The pack's shape, the contract every front shares (the Desktop front's extractor
//! writes it, this module and the platform loader read it):
//!
//! ```text
//! <data folder>/assets/
//!   win31/  win95/  win98/  win2000/  winxp/  vista/  win7/
//!     manifest.txt            (optional; see below)
//!     alt-tab/icon-default.png
//!     sounds/...  icons/...  wallpaper/...  cursors/...
//! ```
//!
//! - One folder per era, named by `PackEra::dir`.
//! - Inside it, well-known names with `/` for folders (`alt-tab/icon-default`,
//!   `sounds/startup`, ...). A picture is `<name>.png` or `<name>.bmp`, a sound
//!   `<name>.wav`: the extractor writes those extensions, the loader tries them.
//! - `manifest.txt` is **required** for anything to be used, and pins every file:
//!   lines of `name = relative/path` and `name.sha256 = <64 hex digits>`, plus the
//!   source medium's own lines, `@source-iso = <file name>` and
//!   `@source-iso-sha256 = <64 hex digits>`. The loader verifies a file's SHA-256
//!   against the manifest before using it; a file with no pinned fingerprint, or a
//!   mismatching one, is not used — the drawn fallback stands instead. Paths are
//!   relative and may not leave the era's folder (`safe_relative`); anything else is
//!   refused with a warning.
//! - The extractor's side of the contract (Athrio's complement, 2026-12-16): the ISO
//!   is opened read-only and left intact, its SHA-256 taken before and after (the
//!   known hashes live in `isos-sha256.txt` beside the media) and recorded in the
//!   manifest; each asset file is **byte for byte** the resource as stored on the
//!   medium — no recompression, transcoding, resizing or resampling, ever. Any
//!   conversion (decoding a picture, scaling an icon, playing a sound) happens in
//!   memory at runtime only, and the file on disk is never rewritten.
//! - Vista and 7 note (2026-12-16): their ISOs are temporarily missing from the
//!   owner's media folder (a quota cleanup took them; their hashes remain recorded),
//!   so no Vista/7 asset is extracted or invented until they return. The loader is
//!   era-generic and ready; those looks use the neutral code-drawn fallback meanwhile.
//! - Names are lowercase letters, digits, `-`, `_` and `/` (`valid_name`).
//!
//! This module is the pure half: eras, names, the manifest and its rules, tested
//! headless. Reading the files is the platform layer's (`platform/win/src/era_assets.rs`).

use crate::theme::{BarStyle, Era};

/// An era of the asset pack: every look Bevel95 shows, 3.1 included (its Task List
/// and desktop take the pack's icons and sounds too).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PackEra {
    Win31,
    Win95,
    Win98,
    Win2000,
    Xp,
    Vista,
    Seven,
}

impl PackEra {
    pub const ALL: [PackEra; 7] = [
        PackEra::Win31,
        PackEra::Win95,
        PackEra::Win98,
        PackEra::Win2000,
        PackEra::Xp,
        PackEra::Vista,
        PackEra::Seven,
    ];

    /// The era's folder in the pack (`assets/<dir>/...`).
    pub const fn dir(self) -> &'static str {
        match self {
            PackEra::Win31 => "win31",
            PackEra::Win95 => "win95",
            PackEra::Win98 => "win98",
            PackEra::Win2000 => "win2000",
            PackEra::Xp => "winxp",
            PackEra::Vista => "vista",
            PackEra::Seven => "win7",
        }
    }

    /// The pack era of a look (the bar style over its era, as `theme::era_under`).
    pub fn of(era: Era, style: BarStyle) -> PackEra {
        match style {
            BarStyle::Win31 => PackEra::Win31,
            BarStyle::Xp => PackEra::Xp,
            BarStyle::Vista => PackEra::Vista,
            BarStyle::Seven => PackEra::Seven,
            BarStyle::Classic => match era {
                Era::Win95 => PackEra::Win95,
                Era::Win98 => PackEra::Win98,
                Era::Win2000 => PackEra::Win2000,
            },
        }
    }
}

/// The switcher's fallback icon: the era's default application picture (what its
/// Windows showed for a program with no icon of its own — `IDI_APPLICATION` and its
/// kin, as the extractor takes it from the person's media). Without it, the core
/// draws a neutral plain window by code.
pub const ALT_TAB_ICON: &str = "alt-tab/icon-default";

/// An optional sound as the choice steps. No Windows of these eras played one for
/// Alt-Tab, so a faithful pack has no such file and the switcher is silent; the name
/// exists so a pack that deliberately adds one is honoured, never invented here.
pub const ALT_TAB_SOUND: &str = "alt-tab/sound-step";

/// Whether `name` is a well-known asset name: lowercase letters, digits, `-`, `_`,
/// and `/` between parts (never leading, trailing or doubled).
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('/')
        && !name.ends_with('/')
        && !name.contains("//")
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '/'))
}

/// Whether `path` may be read inside an era's folder: relative, `/`-separated, no
/// `..`, no drive, no backslash, no empty part. The pack is the person's own, but a
/// manifest is data and is never trusted to wander the disk.
pub fn safe_relative(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 256
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains(':')
        && path.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Where the extractor writes a picture asset by default, relative to the data
/// folder: `assets/win95/alt-tab/icon-default.png` (or `.bmp`, or the resource's own
/// native extension — byte for byte as stored). The manifest still has to name and
/// pin the file for the loader to use it.
pub fn picture_paths(era: PackEra, name: &str) -> [String; 2] {
    [format!("assets/{}/{name}.png", era.dir()), format!("assets/{}/{name}.bmp", era.dir())]
}

/// Where the extractor writes a sound asset by default, relative to the data folder
/// (the manifest still has to name and pin it).
pub fn sound_path(era: PackEra, name: &str) -> String {
    format!("assets/{}/{name}.wav", era.dir())
}

/// An era's `manifest.txt`, read: the source medium it was extracted from (its file
/// name and SHA-256, taken before and after extraction with the medium read-only and
/// intact), and each name's file (relative to the era's folder) with its pinned
/// SHA-256 fingerprint. An asset without a fingerprint is never used.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    source_iso: Option<String>,
    source_iso_sha256: Option<[u8; 32]>,
    files: Vec<(String, String)>,
    hashes: Vec<(String, [u8; 32])>,
}

impl Manifest {
    /// The file a name maps to, relative to the era's folder.
    pub fn file(&self, name: &str) -> Option<&str> {
        self.files.iter().find(|(n, _)| n == name).map(|(_, f)| f.as_str())
    }

    /// The fingerprint a name is pinned to, if the manifest pins it.
    pub fn sha256(&self, name: &str) -> Option<[u8; 32]> {
        self.hashes.iter().find(|(n, _)| n == name).map(|(_, h)| *h)
    }

    /// The source medium's file name, as the extractor recorded it.
    pub fn source_iso(&self) -> Option<&str> {
        self.source_iso.as_deref()
    }

    /// The source medium's SHA-256, as recorded before and after extraction.
    pub fn source_iso_sha256(&self) -> Option<[u8; 32]> {
        self.source_iso_sha256
    }

    /// Whether the manifest names nothing (no file, or an empty one): nothing in the
    /// era's folder is used then, however the files there are named.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.hashes.is_empty()
    }
}

/// Reads a manifest. Lines it does not understand are skipped and described in the
/// returned warnings, as `config::parse` does with settings; a later line for the
/// same name wins, as there.
pub fn parse_manifest(text: &str) -> (Manifest, Vec<String>) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut manifest = Manifest::default();
    let mut warnings = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut warn = |what: &str| warnings.push(format!("line {}: {what}", n + 1));
        let Some((key, value)) = line.split_once('=') else {
            warn("expected `name = relative/path`");
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        // The source medium's own lines. Its name is a file name only (no path): it
        // is recorded, never opened by the loader.
        if key == "@source-iso" {
            if value.is_empty() || value.contains(['/', '\\', ':']) {
                warn("the source ISO is named by its file name only");
            } else {
                manifest.source_iso = Some(value.to_string());
            }
            continue;
        }
        if key == "@source-iso-sha256" {
            match unhex32(value) {
                Some(hash) => manifest.source_iso_sha256 = Some(hash),
                None => warn("a fingerprint is 64 hexadecimal digits"),
            }
            continue;
        }
        if let Some(name) = key.strip_suffix(".sha256") {
            if !valid_name(name) {
                warn("not an asset name");
                continue;
            }
            match unhex32(value) {
                Some(hash) => {
                    manifest.hashes.retain(|(n, _)| n != name);
                    manifest.hashes.push((name.to_string(), hash));
                }
                None => warn("a fingerprint is 64 hexadecimal digits"),
            }
            continue;
        }
        if !valid_name(key) {
            warn("not an asset name");
            continue;
        }
        if !safe_relative(value) {
            warn("the file must be a relative path inside the era's folder");
            continue;
        }
        manifest.files.retain(|(n, _)| n != key);
        manifest.files.push((key.to_string(), value.to_string()));
    }
    (manifest, warnings)
}

/// 64 hexadecimal digits as 32 bytes.
fn unhex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, pair) in text.as_bytes().chunks(2).enumerate() {
        let digit = |b: u8| match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        };
        out[i] = digit(pair[0])? * 16 + digit(pair[1])?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every look has its pack era and folder, 3.1 included.
    #[test]
    fn every_look_has_its_pack_era() {
        assert_eq!(PackEra::of(Era::Win95, BarStyle::Win31), PackEra::Win31);
        assert_eq!(PackEra::of(Era::Win95, BarStyle::Classic), PackEra::Win95);
        assert_eq!(PackEra::of(Era::Win98, BarStyle::Classic), PackEra::Win98);
        assert_eq!(PackEra::of(Era::Win2000, BarStyle::Classic), PackEra::Win2000);
        assert_eq!(PackEra::of(Era::Win2000, BarStyle::Xp), PackEra::Xp);
        assert_eq!(PackEra::of(Era::Win2000, BarStyle::Vista), PackEra::Vista);
        assert_eq!(PackEra::of(Era::Win2000, BarStyle::Seven), PackEra::Seven);
        let dirs: Vec<&str> = PackEra::ALL.iter().map(|e| e.dir()).collect();
        assert_eq!(dirs, ["win31", "win95", "win98", "win2000", "winxp", "vista", "win7"]);
        assert_eq!(
            picture_paths(PackEra::Win95, ALT_TAB_ICON),
            ["assets/win95/alt-tab/icon-default.png", "assets/win95/alt-tab/icon-default.bmp"]
        );
        assert_eq!(sound_path(PackEra::Seven, ALT_TAB_SOUND), "assets/win7/alt-tab/sound-step.wav");
    }

    /// Names and paths that may not be trusted are refused.
    #[test]
    fn names_and_paths_are_kept_inside_the_pack() {
        for name in ["alt-tab/icon-default", "sounds/startup", "icons/my-computer_32"] {
            assert!(valid_name(name), "{name}");
        }
        for name in ["", "/sounds/startup", "sounds/", "sounds//startup", "Sounds/Startup", "sounds/start up", "../secret"] {
            assert!(!valid_name(name), "{name}");
        }
        for path in ["alt-tab/icon-default.png", "sounds/startup.wav", "a/b/c.bmp"] {
            assert!(safe_relative(path), "{path}");
        }
        for path in ["", "/etc/passwd", "../secret.png", "a/../../b.png", "C:\\windows\\x.png", "a\\b.png", "a//b.png", "./a.png"] {
            assert!(!safe_relative(path), "{path}");
        }
    }

    /// A manifest maps names to files and pins fingerprints; bad lines warn and are
    /// skipped, a later line wins.
    #[test]
    fn a_manifest_maps_and_pins() {
        let hash = "ab".repeat(32);
        let text = format!(
            "# the win95 pack, extracted 2026-12-16\n\
             @source-iso = Windows 95 English.iso\n\
             @source-iso-sha256 = {}\n\
             alt-tab/icon-default = icons/default-app.png\n\
             alt-tab/icon-default.sha256 = {hash}\n\
             sounds/startup = sounds/startup.wav # from the person's media\n\
             sounds/startup = sounds/startup-2.wav\n",
            "cd".repeat(32)
        );
        let (manifest, warnings) = parse_manifest(&text);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(manifest.source_iso(), Some("Windows 95 English.iso"));
        assert_eq!(manifest.source_iso_sha256(), Some([0xCD; 32]));
        assert_eq!(manifest.file(ALT_TAB_ICON), Some("icons/default-app.png"));
        assert_eq!(manifest.sha256(ALT_TAB_ICON), Some([0xAB; 32]));
        assert_eq!(manifest.file("sounds/startup"), Some("sounds/startup-2.wav"), "the later line wins");
        assert_eq!(manifest.file("sounds/shutdown"), None);
        assert!(!manifest.is_empty());

        let (bad, warnings) = parse_manifest(
            "no equals here\n\
             ../escape = x.png\n\
             sounds/startup = ../../secret.wav\n\
             sounds/startup.sha256 = not-hex\n\
             sounds/ok = sounds/ok.wav\n",
        );
        assert_eq!(warnings.len(), 4, "{warnings:?}");
        assert_eq!(bad.file("sounds/ok"), Some("sounds/ok.wav"));
        assert_eq!(bad.file("sounds/startup"), None, "a path out of the folder is refused whole");
        assert!(parse_manifest("").0.is_empty());
    }
}
