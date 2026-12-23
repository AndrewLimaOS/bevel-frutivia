//! Era sounds replacing the host Windows sounds (Athrio, 2026-12-22:
//! "os sons funcionais de cada era 'substituindo' os sons originais
//! do Windows hospedeiro").
//!
//! When an era with a mounted pack is applied and `host_sounds` is on
//! (the default; Settings > Theme > "Era sounds replace Windows
//! sounds"), each host sound event the era's medium carries a sound
//! for (`bevel_core::era_assets::host_sound_events`) is pointed, in
//! the person's own HKCU AppEvents scheme, at the extracted file in
//! the local pack. No system file is modified and no volume is
//! touched: the era's own files play at the host's own level, soft
//! as the era shipped them.
//!
//! Reversible exactly: before the first change, every event's
//! previous value (or its absence) is backed up to
//! `<data>/host-sounds-backup.txt`. Turning the option off, applying
//! "Without any ISO", or restoring puts those exact values back and
//! removes the backup. Applying another era re-points the events
//! from the same backup, so the original scheme is never lost
//! under a stack of eras.

use std::path::PathBuf;

use bevel_core::era_assets::{host_sound_events, PackEra};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegSetValueExW,
};

use crate::log::log;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn event_key(app: &str, event: &str) -> String {
    format!("AppEvents\\Schemes\\Apps\\{app}\\{event}\\.Current")
}

fn backup_path() -> PathBuf {
    crate::log::data_dir().join("host-sounds-backup.txt")
}

/// The current default value of an event key, when it has one.
fn read_event(app: &str, event: &str) -> Option<String> {
    let key = wide(&event_key(app, event));
    let mut size: u32 = 0;
    // SAFETY: plain registry reads with NUL-terminated names.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            std::ptr::null(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if status != 0 || size == 0 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            std::ptr::null(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    while buf.last() == Some(&0) {
        buf.pop();
    }
    Some(String::from_utf16_lossy(&buf))
}

fn write_event(app: &str, event: &str, value: Option<&str>) -> bool {
    let key = wide(&event_key(app, event));
    let mut handle: HKEY = std::ptr::null_mut();
    // SAFETY: creating/opening the person's own AppEvents key.
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut handle,
            std::ptr::null_mut(),
        )
    };
    if status != 0 {
        return false;
    }
    let ok = match value {
        Some(text) => {
            let data = wide(text);
            // SAFETY: handle is ours; data is a NUL-terminated string.
            unsafe {
                RegSetValueExW(
                    handle,
                    std::ptr::null(),
                    0,
                    REG_SZ,
                    data.as_ptr().cast(),
                    (data.len() * 2) as u32,
                ) == 0
            }
        }
        // SAFETY: deleting the default value restores "no sound file".
        None => unsafe { RegDeleteValueW(handle, std::ptr::null()) == 0 },
    };
    // SAFETY: closing our handle.
    unsafe { RegCloseKey(handle) };
    ok
}

/// Every event any era can take over, once.
fn all_events() -> Vec<(&'static str, &'static str)> {
    let mut events = Vec::new();
    for era in PackEra::ALL {
        for (app, event, _) in host_sound_events(era) {
            if !events.contains(&(*app, *event)) {
                events.push((*app, *event));
            }
        }
    }
    events
}

/// Backs up the person's current scheme exactly, once: a line per
/// event, `app<TAB>event<TAB>value`, an empty value for none. An
/// existing backup is the original and is never overwritten.
fn ensure_backup() -> bool {
    let path = backup_path();
    if path.is_file() {
        return true;
    }
    let mut lines = vec![
        "# Bevel Frutivia: the host Windows sounds before the era sounds".to_string(),
        "# replaced them (Athrio, 2026-12-22). Restored exactly when the".to_string(),
        "# option is turned off; delete nothing here by hand.".to_string(),
    ];
    for (app, event) in all_events() {
        let value = read_event(app, event).unwrap_or_default();
        lines.push(format!("{app}\t{event}\t{value}"));
    }
    std::fs::write(&path, lines.join("\n") + "\n").is_ok()
}

/// Applies an era's extracted sounds as the host's. Events whose
/// file is not in the mounted pack keep the host sound, named in
/// the log. Returns how many events were pointed at the pack.
pub fn apply(era: PackEra) -> usize {
    if !ensure_backup() {
        log("era sounds: the backup could not be written; host sounds left alone");
        return 0;
    }
    let pack = crate::era_assets::pack_root().join(era.dir());
    let mut applied = 0;
    let mut missing: Vec<&str> = Vec::new();
    for (app, event, sound) in host_sound_events(era) {
        // Pack sound files stand at sounds/<name>.wav (extractor).
        let file = pack.join(format!("{sound}.wav"));
        if file.is_file() {
            if write_event(app, event, Some(&file.display().to_string())) {
                applied += 1;
            }
        } else {
            missing.push(*event);
        }
    }
    log(&format!(
        "era sounds {}: {applied} host event(s) now play the era's extracted sounds{}",
        era.dir(),
        if missing.is_empty() {
            String::new()
        } else {
            format!("; kept the host sound (no file in the pack): {}", missing.join(", "))
        }
    ));
    applied
}

/// Restores the backed-up host scheme exactly and removes the
/// backup. No backup: nothing was replaced, nothing to do.
pub fn restore() {
    let path = backup_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let mut restored = 0;
    for line in text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let mut parts = line.splitn(3, '\t');
        let (Some(app), Some(event), value) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let value = value.filter(|v| !v.is_empty());
        if write_event(app, event, value) {
            restored += 1;
        }
    }
    let _ = std::fs::remove_file(&path);
    log(&format!(
        "era sounds: the host Windows sounds are restored exactly ({restored} event(s))"
    ));
}
