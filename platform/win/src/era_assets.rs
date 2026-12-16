//! Reading the user's own era asset pack on Windows (Athrio's decision, 2026-12-16;
//! the pack's shape and rules are the core's, `bevel_core::era_assets` until
//! the coordinator moves it to `bevel_core::era_assets`): pictures and sounds of an
//! era, extracted locally from the person's own Windows media into
//! `<data folder>/assets/<era>/...`, beside settings.txt. Nothing here is committed
//! or shipped: without the pack every caller falls back to its neutral picture drawn
//! by code, and with it the era's real picture or sound is used.
//!
//! The manifest is required and every file is pinned: a picture or sound is used
//! only where the era's `manifest.txt` names it **and** its SHA-256 matches the
//! pinned fingerprint, verified on the bytes before anything is decoded or played
//! (Athrio's complement, 2026-12-16). The files themselves are byte for byte the
//! resources as stored on the person's medium — never recompressed, transcoded,
//! resized or resampled by the extractor, and never rewritten here; decoding and
//! scaling happen in memory at runtime only. A sound is played from the verified
//! bytes in memory, so what was checked is what is heard. Paths from a manifest are
//! the core's `safe_relative` ones, joined under the era's folder and nowhere else.
//! Nothing of a file's name or path is logged beyond the asset's well-known name and
//! era. Vista/7's ISOs are temporarily missing from the owner's media (2026-12-16):
//! nothing of theirs is extracted or invented, those looks use the neutral fallback
//! until the media return, and this loader needs no change then.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

use bevel_core::era_assets::{self as pack, Manifest, PackEra};
use bevel_core::fb::Icon;
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

use crate::log::log;

/// The largest picture file taken for an icon (a wallpaper is another front's, with
/// its own reader): far above any era icon, far below a mistake.
const MAX_ICON_BYTES: u64 = 4 * 1024 * 1024;

thread_local! {
    /// Each era's manifest as first read (None: no manifest file), and each picture
    /// asked for, kept whole — including its absence, so a missing pack is one look
    /// at the disk per asset, not one per opening. A pack extracted while the bar
    /// runs is met at the next start (or `forget`).
    static MANIFESTS: RefCell<HashMap<PackEra, Option<Manifest>>> = RefCell::new(HashMap::new());
    static PICTURES: RefCell<HashMap<(PackEra, String), Option<Icon>>> = RefCell::new(HashMap::new());
}

/// The pack's root: `assets` beside settings.txt in the data folder.
pub fn pack_root() -> PathBuf {
    crate::log::data_dir().join("assets")
}

/// Forgets what was read (a pack just extracted, a look's assets changed on disk):
/// the next asking reads afresh.
#[allow(dead_code)] // settings/extractor refresh hook, wired when the pack UI lands
pub fn forget() {
    MANIFESTS.with(|m| m.borrow_mut().clear());
    PICTURES.with(|p| p.borrow_mut().clear());
}

/// An era's manifest, read once. A manifest that cannot be read is no manifest (the
/// well-known paths still apply); its warnings are logged by count, never its text.
fn manifest(era: PackEra) -> Option<Manifest> {
    if let Some(read) = MANIFESTS.with(|m| m.borrow().get(&era).cloned()) {
        return read;
    }
    let path = pack_root().join(era.dir()).join("manifest.txt");
    let read = std::fs::read_to_string(&path).ok().map(|text| {
        let (manifest, warnings) = pack::parse_manifest(&text);
        if !warnings.is_empty() {
            log(&format!("era assets {}: {} manifest line(s) refused", era.dir(), warnings.len()));
        }
        manifest
    });
    MANIFESTS.with(|m| m.borrow_mut().insert(era, read.clone()));
    read
}

/// An asset's verified bytes: the manifest names its file and pins its SHA-256, the
/// file is read whole, and the fingerprint must match before anything is done with
/// it. No manifest, no pin, no match, too large: `None`, and the caller falls back.
/// The file is only ever read, never written.
fn verified(era: PackEra, name: &str, max_bytes: u64) -> Option<Vec<u8>> {
    let manifest = manifest(era)?;
    let (file, want) = (manifest.file(name)?, manifest.sha256(name)?);
    let path = pack_root().join(era.dir()).join(file);
    let bytes = std::fs::read(&path).ok()?;
    if bytes.len() as u64 > max_bytes {
        log(&format!("era assets {}: {name} is larger than taken; not used", era.dir()));
        return None;
    }
    if bevel_core::package::sha256(&bytes) != want {
        log(&format!("era assets {}: {name} does not match its manifest fingerprint; not used", era.dir()));
        return None;
    }
    Some(bytes)
}

/// A picture asset as an icon (the era's default application picture, say), or `None`
/// where the pack has none — the caller draws its neutral fallback then. Decoded by
/// Windows itself (`picture_file`, GDI+), at most 256 a side.
pub fn picture(era: PackEra, name: &str) -> Option<Icon> {
    if !pack::valid_name(name) {
        return None;
    }
    let key = (era, name.to_string());
    if let Some(read) = PICTURES.with(|p| p.borrow().get(&key).cloned()) {
        return read;
    }
    let read = verified(era, name, MAX_ICON_BYTES).and_then(|bytes| {
        // Decoded in memory only; the file stays byte for byte as extracted.
        let picture = crate::picture_file::read_owned_within(std::borrow::Cow::Owned(bytes), 256).ok()?;
        (picture.width > 0 && picture.height > 0 && picture.pixels.len() == (picture.width * picture.height) as usize)
            .then_some(Icon { width: picture.width, height: picture.height, pixels: picture.pixels })
    });
    PICTURES.with(|p| p.borrow_mut().insert(key, read.clone()));
    read
}

/// The largest sound file taken (a startup sound, not a song).
const MAX_SOUND_BYTES: u64 = 16 * 1024 * 1024;

thread_local! {
    /// The verified bytes of the sound now playing: `SND_MEMORY | SND_ASYNC` plays
    /// from memory, so the bytes must outlive the call. Replaced by the next sound
    /// (which stops this one, as PlaySound does), kept until then.
    static PLAYING: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Plays a sound asset if the pack has one, verified: the era's real sound from the
/// person's media, byte for byte, or silence (no default beep, ever).
pub fn play(era: PackEra, name: &str) {
    if !pack::valid_name(name) {
        return;
    }
    let Some(bytes) = verified(era, name, MAX_SOUND_BYTES) else {
        return;
    };
    PLAYING.with(|playing| {
        let mut playing = playing.borrow_mut();
        *playing = bytes;
        // SAFETY: the verified WAV bytes in memory, kept in `PLAYING` until the next
        // sound replaces them; SND_NODEFAULT keeps an unreadable sound silent.
        unsafe { PlaySoundW(playing.as_ptr().cast(), core::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    });
}
