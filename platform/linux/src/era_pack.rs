//! The person's era asset pack on Linux (Athrio, 2026-12-21: inserting
//! an era's ISO changes everything of that era, without touching a
//! system file, 3.1 to 7 without exception). The Windows host reads
//! the same pack through `platform/winkit/src/era_pack.rs`; this is the
//! Linux reader of the same contract: pictures extracted locally from
//! the person's own ISO into `<data folder>/assets/<era>/`, pinned by
//! `manifest.txt`, SHA-256 verified on the bytes before decoding,
//! conversion in memory only. Without the pack, callers fall back to
//! their code-drawn pictures -- the documented reduced mode.

use std::collections::HashMap;
use std::sync::Mutex;

use bevel_core::era_assets::{self as pack, PackEra};
use bevel_core::fb::Icon;

use crate::iso_setup::assets_dir;

static CACHE: Mutex<Option<HashMap<(PackEra, String), Option<Icon>>>> = Mutex::new(None);

/// Forgets every cached pack picture (a pack was just built from the
/// person's ISO): the next asking reads the pack afresh, so the active
/// era reflects its ISO without restarting the bar.
pub fn forget() {
    if let Ok(mut guard) = CACHE.lock() {
        *guard = None;
    }
}

static STAMP: Mutex<Option<Vec<(PackEra, Option<std::time::SystemTime>)>>> = Mutex::new(None);

/// Whether any era manifest changed since the last asking (the bar polls
/// this on its minute tick, so a pack built by `--setup-isos` in another
/// process reloads live, no restart). The first asking only records.
pub fn changed() -> bool {
    let now: Vec<(PackEra, Option<std::time::SystemTime>)> = pack::PackEra::ALL
        .into_iter()
        .map(|era| {
            let stamp = std::fs::metadata(assets_dir().join(era.dir()).join("manifest.txt"))
                .and_then(|m| m.modified())
                .ok();
            // A pack switched off/on in Add ISOs reloads live too.
            let stamp = if assets_dir().join(era.dir()).join("disabled").is_file() {
                None
            } else {
                stamp
            };
            (era, stamp)
        })
        .collect();
    let mut guard = STAMP.lock().unwrap_or_else(|e| e.into_inner());
    let changed = guard.as_ref().is_some_and(|seen| *seen != now);
    *guard = Some(now);
    if changed {
        forget();
    }
    changed
}

fn verified_bytes(era: PackEra, name: &str, max_bytes: u64) -> Option<Vec<u8>> {
    if !pack::valid_name(name) {
        return None;
    }
    let root = assets_dir().join(era.dir());
    if root.join("disabled").is_file() {
        return None; // switched off in Add ISOs (unticked)
    }
    let text = std::fs::read_to_string(root.join("manifest.txt")).ok()?;
    let (manifest, _warnings) = pack::parse_manifest(&text);
    let (file, want) = (manifest.file(name)?, manifest.sha256(name)?);
    let bytes = std::fs::read(root.join(file)).ok()?;
    if bytes.len() as u64 > max_bytes || bevel_core::package::sha256(&bytes) != want {
        return None;
    }
    Some(bytes)
}

/// One pack picture, cached; decoded in memory (ICO/BMP by the core,
/// PNG/JPEG account pictures by the core's decoders where they stand).
pub fn picture(era: PackEra, name: &str) -> Option<Icon> {
    let key = (era, name.to_string());
    if let Ok(guard) = CACHE.lock()
        && let Some(hit) = guard.as_ref().and_then(|c| c.get(&key))
    {
        return hit.clone();
    }
    let picture = verified_bytes(era, name, 4 * 1024 * 1024).and_then(|bytes| {
        pack::decode_ico(&bytes, 48).or_else(|| pack::decode_bmp(&bytes))
    });
    let icon = picture.and_then(|p| {
        (p.width > 0 && p.height > 0 && p.pixels.len() == (p.width * p.height) as usize)
            .then_some(Icon { width: p.width, height: p.height, pixels: p.pixels })
    });
    if let Ok(mut guard) = CACHE.lock() {
        guard.get_or_insert_with(HashMap::new).insert(key, icon.clone());
    }
    icon
}
