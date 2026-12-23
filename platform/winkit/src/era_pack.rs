//! The person's era asset pack, read by every program (lot 10,
//! 2026-12-17): pictures extracted locally from their own Windows ISO
//! into `<data folder>/assets/<era>/`, pinned by `manifest.txt`.
//! A picture is used only where the manifest names it and its SHA-256
//! matches the pin, verified on the bytes before decoding; decoding
//! and scaling happen in memory only, the file stays byte for byte.
//! Without the pack, callers fall back to their code-drawn pictures --
//! the documented no-pack mode, never presented as the era's own.

use std::collections::HashMap;
use std::path::PathBuf;

use bevel_core::era_assets::{self as pack, Manifest, PackEra};
use bevel_core::era_icons::PackIcons;
use bevel_core::fb::Icon;

use crate::log::log;

/// The pack's root: `assets` beside settings.txt in the data folder.
pub fn pack_root() -> PathBuf {
    crate::log::data_dir().join("assets")
}

fn manifest(era: PackEra) -> Option<Manifest> {
    // A pack switched off in Add ISOs (unticked) is not used at all.
    if pack_root().join(era.dir()).join("disabled").is_file() {
        return None;
    }
    let path = pack_root().join(era.dir()).join("manifest.txt");
    let text = std::fs::read_to_string(&path).ok()?;
    let (manifest, warnings) = pack::parse_manifest(&text);
    if !warnings.is_empty() {
        log(&format!("era pack {}: {} manifest line(s) refused", era.dir(), warnings.len()));
    }
    Some(manifest)
}

/// An asset's verified bytes, or `None` (no manifest, no pin, mismatch,
/// too large): the caller falls back then.
pub fn verified_bytes(era: PackEra, name: &str, max_bytes: u64) -> Option<Vec<u8>> {
    if !pack::valid_name(name) {
        return None;
    }
    let manifest = manifest(era)?;
    let (file, want) = (manifest.file(name)?, manifest.sha256(name)?);
    let bytes = std::fs::read(pack_root().join(era.dir()).join(file)).ok()?;
    if bytes.len() as u64 > max_bytes {
        log(&format!("era pack {}: {name} is larger than taken; not used", era.dir()));
        return None;
    }
    if bevel_core::package::sha256(&bytes) != want {
        log(&format!("era pack {}: {name} does not match its manifest fingerprint; not used", era.dir()));
        return None;
    }
    Some(bytes)
}

/// A pack picture, cached for the process: the bar paints often and
/// the pack does not change under a running program (a look change
/// restarts the reading through the same cache keys).
static CACHE: std::sync::Mutex<Option<HashMap<(PackEra, String), Option<Icon>>>> =
    std::sync::Mutex::new(None);

/// Forgets every cached pack picture (a pack was just built from the
/// person's ISO): the next asking reads the pack afresh.
pub fn forget() {
    if let Ok(mut guard) = CACHE.lock() {
        *guard = None;
    }
}

pub fn picture_cached(era: PackEra, name: &str) -> Option<Icon> {
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let cache = guard.get_or_insert_with(HashMap::new);
    let key = (era, name.to_string());
    if let Some(hit) = cache.get(&key) {
        return hit.clone();
    }
    drop(guard);
    let picture = picture(era, name);
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    guard.get_or_insert_with(HashMap::new).insert(key, picture.clone());
    picture
}

/// One pack picture as an icon at most 256 a side, decoded in memory:
/// ICO/CUR/BMP by the core, PNG/JPEG (and a PNG-compressed icon entry)
/// by Windows itself through `picture_file`.
pub fn picture(era: PackEra, name: &str) -> Option<Icon> {
    let bytes = verified_bytes(era, name, 4 * 1024 * 1024)?;
    let picture = pack::decode_ico(&bytes, 48)
        .or_else(|| pack::decode_bmp(&bytes))
        .or_else(|| {
            crate::picture_file::read_owned_within(std::borrow::Cow::Owned(bytes), 256)
                .ok()
                .map(|p| bevel_core::display::Picture { width: p.width, height: p.height, pixels: p.pixels })
        })?;
    (picture.width > 0 && picture.height > 0 && picture.pixels.len() == (picture.width * picture.height) as usize)
        .then_some(Icon { width: picture.width, height: picture.height, pixels: picture.pixels })
}

/// Every named picture the pack holds for `era`, by well-known name:
/// what a surface hands its window (`era_icons::PackIcons`).
pub fn pack_icons<'a>(era: PackEra, names: impl IntoIterator<Item = &'a str>) -> PackIcons {
    let mut icons = HashMap::new();
    for name in names {
        if let Some(icon) = picture(era, name) {
            icons.insert(name.to_string(), icon);
        }
    }
    icons
}

/// Loads the desktop/folder system pictures of `era` from the pack
/// into the core painters' table (`era_icons::set_desktop_pack`), so
/// the desktop and folder windows use the ISO's own icons at once.
/// Called when a look loads and when a pack was just built.
pub fn refresh_desktop_pack(era: PackEra) {
    forget();
    let icons = pack_icons(era, bevel_core::era_icons::DESKTOP_NAMES.iter().copied());
    bevel_core::era_icons::set_desktop_pack(era, icons);
    // Vista/7 caption buttons and glass frame from the pack (Athrio,
    // 2026-12-23): the DWMWindow/Window bitmaps cut from the person's
    // aero.msstyles, so every adapted window wears the ISO's own
    // buttons. No pack (or a pack predating caption extraction, which
    // the stale-pack re-mount rebuilds): reduced code-drawn buttons.
    let aero_era = match era {
        PackEra::Vista => Some(bevel_core::aero_frame::Era::Vista),
        PackEra::Seven => Some(bevel_core::aero_frame::Era::Seven),
        _ => None,
    };
    if let Some(aero_era) = aero_era {
        let caption = pack_icons(era, bevel_core::aero_frame::CAPTION_NAMES.iter().copied());
        if caption.contains_key("caption/close-alone-active") {
            log(&format!(
                "era pack {}: {} caption pictures from aero.msstyles stand",
                era.dir(),
                caption.len()
            ));
        } else {
            log(&format!(
                "era pack {}: no caption pictures (pack predates caption extraction or none mounted); reduced code-drawn buttons",
                era.dir()
            ));
        }
        bevel_core::aero_frame::set_caption_pack(aero_era, caption);
    }
}

/// The Control Panel's pack pictures for a look: every applet and
/// category of the catalogue, plus the Panel's own icon.
pub fn control_panel_icons(look: bevel_core::control_panel::Look) -> PackIcons {
    let era = match look {
        bevel_core::control_panel::Look::Win31 => PackEra::Win31,
        bevel_core::control_panel::Look::Win95 => PackEra::Win95,
        bevel_core::control_panel::Look::Win98 => PackEra::Win98,
        bevel_core::control_panel::Look::Win2000 => PackEra::Win2000,
        bevel_core::control_panel::Look::Xp => PackEra::Xp,
        bevel_core::control_panel::Look::Vista => PackEra::Vista,
        bevel_core::control_panel::Look::Seven => PackEra::Seven,
    };
    let mut names: Vec<String> = vec!["icons/control-panel".to_string()];
    for applet in bevel_core::control_panel::catalog(look) {
        names.push(bevel_core::era_icons::applet_name(applet.id));
    }
    for category in bevel_core::control_panel::Category::ALL {
        names.push(bevel_core::era_icons::category_name(category.slug()));
    }
    names.sort();
    names.dedup();
    pack_icons(era, names.iter().map(String::as_str))
}
