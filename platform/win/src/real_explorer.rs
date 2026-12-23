//! The real Explorer of Vista/7, from the person's own ISO (Athrio,
//! 2026-12-22: "Explorer real extraído da minha ISO, igual ao
//! explorer7" -- no recreated Explorer for these eras).
//!
//! The extractor (`tools/dev/extract-era-assets.py`) pulls
//! explorer.exe, its mui, shell32's mui and the Aero theme out of
//! sources/install.wim into `<data>/assets/<era>/explorer-real/`,
//! keeps the original byte for byte (`explorer-original.exe`) and
//! writes the copy that runs (`explorer.exe`) with its
//! SHLWAPI/OLE32/EXPLORERFRAME (Vista: BROWSEUI) imports renamed to
//! wrp64.dll -- the explorer7 arrangement (world-windows-federation/
//! explorer7, GPL-3.0, studied read-only). Our wrp64.dll
//! (`platform/win/explorer-wrapper/`, forwarding-only for now) is
//! copied beside it here, from beside the bar's own executable.
//! Nothing in the system is changed: no shell replacement, no
//! registry, no system file touched; the real Explorer is asked only
//! for a folder window (`/separate,/root,<place>`), Bevel keeps its
//! own bar and Start menu.
//!
//! Honest limit: whether that Explorer stays up on modern Windows
//! (shell32/explorerframe ordinals, SxS, shell namespace, DWM/Aero)
//! is exactly what explorer7's compatibility hooks exist for, and
//! ours does not carry them yet. If the process dies in its first
//! seconds, the recreated folder window opens instead and the log
//! says why -- never Windows 11's or 2000's Explorer in silence.

use std::path::PathBuf;
use std::time::Duration;

use bevel_core::era_assets::PackEra;
use bevel_core::theme::BarStyle;

use crate::log::log;

/// The pack era whose real Explorer a look uses, when it has one.
pub fn era_of(style: BarStyle) -> Option<PackEra> {
    match style {
        BarStyle::Vista => Some(PackEra::Vista),
        BarStyle::Seven => Some(PackEra::Seven),
        _ => None,
    }
}

/// The extracted real Explorer folder for an era, when the pack
/// carries it (the patched copy and its manifest both stand).
fn real_dir(era: PackEra) -> Option<PathBuf> {
    let dir = crate::era_assets::pack_root()
        .join(era.dir())
        .join("explorer-real");
    if dir.join("explorer.exe").is_file() && dir.join("explorer-manifest.txt").is_file() {
        Some(dir)
    } else {
        None
    }
}

/// The argument the real Explorer is asked with for a place: a folder
/// path, or one of the desktop's own ids. Computer and Network are
/// their shell CLSIDs; anything else unknown opens Computer.
pub fn argument_for(id: &str) -> String {
    match id {
        "::my-computer" | "::computer" => {
            "/separate,/root,::{20D04FE0-3AEA-1069-A2D8-08002B30309D}".to_string()
        }
        "::network" => "/separate,/root,::{208D2C60-3AEA-1069-A2D7-08002B30309D}".to_string(),
        "::control-panel" => {
            "/separate,/root,::{21EC2020-3AEA-1069-A2DD-08002B30309D}".to_string()
        }
        _ if id.starts_with("::") => {
            "/separate,/root,::{20D04FE0-3AEA-1069-A2D8-08002B30309D}".to_string()
        }
        path => format!("/separate,/root,{path}"),
    }
}

/// Opens `id` in the real Explorer of the look's era. True when the
/// process was started (a watcher thread opens the recreated folder
/// window instead if it dies at once); false when no real Explorer
/// stands extracted, so the caller falls back itself, named.
pub fn open(style: BarStyle, id: &str) -> bool {
    let Some(era) = era_of(style) else { return false };
    let Some(dir) = real_dir(era) else {
        log(&format!(
            "real Explorer {}: not extracted yet (pick the era's ISO in Add ISOs); \
             the recreated folder window opens instead",
            era.dir()
        ));
        return false;
    };
    // Our wrapper beside the real Explorer, refreshed from beside
    // the bar whenever it differs.
    if let Some(wrapper) = crate::start_menu::companion_program("wrp64.dll") {
        let beside = dir.join("wrp64.dll");
        let same = std::fs::read(&wrapper)
            .ok()
            .zip(std::fs::read(&beside).ok())
            .is_some_and(|(a, b)| a == b);
        if !same {
            if let Err(e) = std::fs::copy(&wrapper, &beside) {
                log(&format!("real Explorer {}: wrp64.dll could not be placed ({e})", era.dir()));
                return false;
            }
        }
    } else {
        log(&format!(
            "real Explorer {}: wrp64.dll is not beside the bar; \
             the recreated folder window opens instead",
            era.dir()
        ));
        return false;
    }
    let exe = dir.join("explorer.exe");
    match std::process::Command::new(&exe)
        .arg(argument_for(id))
        .current_dir(&dir)
        .spawn()
    {
        Ok(mut child) => {
            log(&format!(
                "real Explorer {}: started from the extracted ISO copy",
                era.dir()
            ));
            let fallback_id = id.to_string();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(2500));
                match child.try_wait() {
                    Ok(Some(status)) => {
                        log(&format!(
                            "real Explorer {}: exited at once ({status}); the recreated \
                             folder window opens instead -- shell namespace/SxS/DWM \
                             compatibility is the named limit",
                            era.dir()
                        ));
                        crate::desktop::open_in_recreated_folder_window(&fallback_id);
                    }
                    Ok(None) => {
                        log(&format!("real Explorer {}: still running", era.dir()));
                    }
                    Err(e) => log(&format!("real Explorer {}: wait failed ({e})", era.dir())),
                }
            });
            true
        }
        Err(e) => {
            log(&format!(
                "real Explorer {}: could not start ({e}); the recreated folder window opens instead",
                era.dir()
            ));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_vista_and_seven_have_a_real_explorer() {
        assert_eq!(era_of(BarStyle::Vista), Some(PackEra::Vista));
        assert_eq!(era_of(BarStyle::Seven), Some(PackEra::Seven));
        assert_eq!(era_of(BarStyle::Classic), None);
        assert_eq!(era_of(BarStyle::Xp), None);
    }

    #[test]
    fn places_become_separate_root_arguments() {
        assert!(argument_for("::my-computer").contains("20D04FE0"));
        assert!(argument_for("::network").contains("208D2C60"));
        assert_eq!(argument_for("C:\\Users"), "/separate,/root,C:\\Users");
    }
}
