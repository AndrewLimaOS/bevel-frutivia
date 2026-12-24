//! The real tray components of XP/Vista/7, from the person's own ISO
//! (Athrio, 2026-12-23: "Eu nao quero coisa recriada na bandeja. Eu
//! quero extraido da ISO e portado para o Windows 11 sem mudar os
//! arquivos.").
//!
//! The extractor pulls the era's own tray binaries into
//! `<data>/assets/<era>/tray-real/` -- originals byte for byte, the
//! copies that run with SHLWAPI/OLE32 (and DUI70 when its imported
//! names fit) renamed to our wrp64.dll on Vista/7, exactly the real
//! Explorer arrangement. A click on the bar's speaker, network or
//! battery icon launches the real component:
//!
//! - volume: SndVol.exe (Vista/7, `-f` flyout, plain/`-r` mixer),
//!   sndvol32.exe (XP, `/t` tray volume, plain mixer);
//! - network: van.dll's RunVANW (Vista/7 View Available Networks, the
//!   flyout the tray icon opened; pnidui.dll stands beside it),
//!   ncpa.cpl (XP Network Connections, netshell/wzcdlg beside it);
//! - battery: powercfg.cpl (the era Power Options applet in all
//!   three eras, batmeter/powercpl beside it).
//!
//! DLL-hosted components run through the host's rundll32 with the
//! extracted folder first on the child's PATH, so wrp64.dll and the
//! era's own DLLs load from the pack; no system file is changed and
//! nothing is registered. XP's binaries are x86 under WOW64: the
//! 32-bit rundll32 hosts its applets, and wrp64.dll (x64) cannot wrap
//! them -- XP copies keep host imports except BatMeter.dll, renamed
//! to the extracted batmetr.dll (named in the pack manifest).
//!
//! If a component dies at once, the watcher logs its exit code in
//! hex, the tail of wrp64.log (Vista/7) and a named probable cause,
//! then opens the recreated panel as the named fallback -- never
//! Windows 11's flyout in silence, never recreated passed as real.
//! What only the owner's Windows can prove is in
//! docs/windows-parity.md.

use std::path::PathBuf;
use std::time::Duration;

use bevel_core::era_assets::PackEra;
use bevel_core::theme::BarStyle;

use crate::log::log;
use crate::real_explorer::{decode_exit_code, exit_code_text};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Component {
    Volume,
    Network,
    Battery,
}

impl Component {
    pub fn name(self) -> &'static str {
        match self {
            Component::Volume => "volume",
            Component::Network => "network",
            Component::Battery => "battery",
        }
    }
}

/// The pack era whose real tray a look uses, when it has one.
pub fn era_of(style: BarStyle) -> Option<PackEra> {
    match style {
        BarStyle::Xp => Some(PackEra::Xp),
        BarStyle::Vista => Some(PackEra::Vista),
        BarStyle::Seven => Some(PackEra::Seven),
        _ => None,
    }
}

/// What a click launches: program (relative to tray-real, or a host
/// rundll32) and its arguments. `full` is the double-click/mixer
/// form of volume; network and battery have one form each.
pub fn command_for(era: PackEra, component: Component, full: bool) -> Option<(String, Vec<String>)> {
    let rundll = if era == PackEra::Xp {
        "C:\\Windows\\SysWOW64\\rundll32.exe"
    } else {
        "C:\\Windows\\System32\\rundll32.exe"
    };
    let cpl = |file: &str| {
        (
            rundll.to_string(),
            vec![
                "shell32.dll,Control_RunDLL".to_string(),
                format!("{{DIR}}\\{file}"),
            ],
        )
    };
    match (era, component) {
        (PackEra::Xp, Component::Volume) => Some((
            "{DIR}\\sndvol32.exe".to_string(),
            if full { Vec::new() } else { vec!["/t".to_string()] },
        )),
        (PackEra::Vista | PackEra::Seven, Component::Volume) => Some((
            "{DIR}\\SndVol.exe".to_string(),
            if full { Vec::new() } else { vec!["-f".to_string()] },
        )),
        (PackEra::Xp, Component::Network) => Some(cpl("ncpa.cpl")),
        (PackEra::Vista | PackEra::Seven, Component::Network) => Some((
            rundll.to_string(),
            vec!["{DIR}\\van.dll,RunVANW".to_string()],
        )),
        (_, Component::Battery) => Some(cpl("powercfg.cpl")),
        _ => None,
    }
}

/// The file whose presence proves the component was extracted.
fn marker(era: PackEra, component: Component) -> &'static str {
    match (era, component) {
        (PackEra::Xp, Component::Volume) => "sndvol32.exe",
        (_, Component::Volume) => "SndVol.exe",
        (PackEra::Xp, Component::Network) => "ncpa.cpl",
        (_, Component::Network) => "van.dll",
        (_, Component::Battery) => "powercfg.cpl",
    }
}

fn tray_dir(era: PackEra) -> Option<PathBuf> {
    let dir = crate::era_assets::pack_root()
        .join(era.dir())
        .join("tray-real");
    if dir.join("tray-manifest.txt").is_file() {
        Some(dir)
    } else {
        None
    }
}

/// Opens the real tray component of the look's era. True when the
/// process started (a watcher opens `fallback` if it dies at once);
/// false when nothing real stands extracted, so the caller falls
/// back itself, named. `fallback` runs on the watcher thread and
/// must only log/launch, not touch bar state directly -- the
/// recreated panels it opens take the bar handle by value.
pub fn open(
    style: BarStyle,
    component: Component,
    full: bool,
    fallback: impl FnOnce() + Send + 'static,
) -> bool {
    let Some(era) = era_of(style) else { return false };
    let Some(dir) = tray_dir(era) else {
        log(&format!(
            "real tray {} {}: not extracted yet (pick the era's ISO in Add ISOs, \
             re-extracting if the pack predates tray-real); the recreated \
             panel opens instead, named as fallback",
            era.dir(),
            component.name()
        ));
        return false;
    };
    if !dir.join(marker(era, component)).is_file() {
        log(&format!(
            "real tray {} {}: {} is not in the pack (see tray-manifest.txt \
             @missing); the recreated panel opens instead, named as fallback",
            era.dir(),
            component.name(),
            marker(era, component)
        ));
        return false;
    }
    // Our wrapper beside the real components (Vista/7), refreshed
    // from beside the bar whenever it differs.
    if era != PackEra::Xp {
        if let Some(wrapper) = crate::start_menu::companion_program("wrp64.dll") {
            let beside = dir.join("wrp64.dll");
            let same = std::fs::read(&wrapper)
                .ok()
                .zip(std::fs::read(&beside).ok())
                .is_some_and(|(a, b)| a == b);
            if !same {
                if let Err(e) = std::fs::copy(&wrapper, &beside) {
                    log(&format!(
                        "real tray {} {}: wrp64.dll could not be placed ({e})",
                        era.dir(),
                        component.name()
                    ));
                    return false;
                }
            }
        } else {
            log(&format!(
                "real tray {} {}: wrp64.dll is not beside the bar; the \
                 recreated panel opens instead, named as fallback",
                era.dir(),
                component.name()
            ));
            return false;
        }
    }
    let Some((program, args)) = command_for(era, component, full) else {
        return false;
    };
    let dir_text = dir.to_string_lossy().into_owned();
    let program = program.replace("{DIR}", &dir_text);
    let args: Vec<String> = args
        .iter()
        .map(|a| a.replace("{DIR}", &dir_text))
        .collect();
    // The extracted folder first on the child's PATH: wrp64.dll and
    // the era's own DLLs (pnidui, batmeter, netshell...) load from
    // the pack, never by registering or replacing a system file.
    let path = match std::env::var_os("PATH") {
        Some(old) => {
            let mut joined = std::ffi::OsString::from(&dir_text);
            joined.push(";");
            joined.push(old);
            joined
        }
        None => std::ffi::OsString::from(&dir_text),
    };
    // Same shunimpl atom as the real Explorer, before the spawn:
    // the tray copies rename SHLWAPI/OLE32 to wrp64.dll too, so
    // shunimpl can be pulled into them the same way.
    crate::real_explorer::ensure_obsolete_shell_atom();
    let (wrapper_log, log_offset) = crate::real_explorer::begin_wrapper_log(
        era,
        &format!("real tray {} {}", era.dir(), component.name()),
    );
    match std::process::Command::new(&program)
        .args(&args)
        .current_dir(&dir)
        .env("PATH", path)
        .env("WRP64_ERA", era.dir())
        .env("WRP64_LOG", &wrapper_log)
        .spawn()
    {
        Ok(mut child) => {
            log(&format!(
                "real tray {} {}: started from the extracted ISO copy \
                 ({program} {}, pid {})",
                era.dir(),
                component.name(),
                args.join(" "),
                child.id()
            ));
            std::thread::spawn(move || {
                let mut waited = Duration::ZERO;
                let step = Duration::from_millis(250);
                let limit = Duration::from_millis(3000);
                loop {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            let code = status.code();
                            log(&format!(
                                "real tray {} {}: exited at once after {} ms, {}",
                                era.dir(),
                                component.name(),
                                waited.as_millis(),
                                exit_code_text(code)
                            ));
                            if let Some(meaning) = decode_exit_code(code) {
                                log(&format!(
                                    "real tray {} {}: {meaning}",
                                    era.dir(),
                                    component.name()
                                ));
                            }
                            if era != PackEra::Xp {
                                if let Ok(bytes) = std::fs::read(&wrapper_log) {
                                    let start = (log_offset as usize).min(bytes.len());
                                    let text =
                                        String::from_utf8_lossy(&bytes[start..]);
                                    let lines: Vec<&str> = text.lines().collect();
                                    for line in
                                        &lines[lines.len().saturating_sub(40)..]
                                    {
                                        log(&format!(
                                            "real tray {} {}: wrp64.log | {line}",
                                            era.dir(),
                                            component.name()
                                        ));
                                    }
                                    if !text.contains("attach: wrp64.dll loaded") {
                                        log(&format!(
                                            "real tray {} {}: probable cause: \
                                             wrp64.dll never loaded (import \
                                             rename missing -- re-extract the \
                                             era ISO -- or the loader died \
                                             before DllMain)",
                                            era.dir(),
                                            component.name()
                                        ));
                                    }
                                }
                            } else {
                                log(&format!(
                                    "real tray {} {}: probable cause: an x86 \
                                     host DLL the XP component imports is \
                                     missing or changed on this Windows \
                                     (WOW64); the exit code above separates \
                                     loader failure from a clean hand-off",
                                    era.dir(),
                                    component.name()
                                ));
                            }
                            log(&format!(
                                "real tray {} {}: the recreated panel opens \
                                 instead, named as fallback -- never \
                                 Windows 11's flyout",
                                era.dir(),
                                component.name()
                            ));
                            crate::real_explorer::finish_wrapper_log(
                                &wrapper_log,
                                &format!(
                                    "exited after {} ms, {}",
                                    waited.as_millis(),
                                    exit_code_text(code)
                                ),
                            );
                            crate::real_explorer::warn_fallback(
                                &format!(
                                    "Bandeja real {} {} / real tray {} {}",
                                    era.dir(),
                                    component.name(),
                                    era.dir(),
                                    component.name()
                                ),
                                &decode_exit_code(code)
                                    .unwrap_or("see the log file named below")
                                    .to_string(),
                                Some(&wrapper_log),
                            );
                            fallback();
                            return;
                        }
                        Ok(None) => {
                            if waited >= limit {
                                log(&format!(
                                    "real tray {} {}: still running after \
                                     {} ms; the component is its own",
                                    era.dir(),
                                    component.name(),
                                    waited.as_millis()
                                ));
                                return;
                            }
                            std::thread::sleep(step);
                            waited += step;
                        }
                        Err(e) => {
                            log(&format!(
                                "real tray {} {}: wait failed ({e})",
                                era.dir(),
                                component.name()
                            ));
                            return;
                        }
                    }
                }
            });
            true
        }
        Err(e) => {
            log(&format!(
                "real tray {} {}: could not start ({e}); the recreated \
                 panel opens instead, named as fallback",
                era.dir(),
                component.name()
            ));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_xp_vista_seven_have_a_real_tray() {
        assert_eq!(era_of(BarStyle::Xp), Some(PackEra::Xp));
        assert_eq!(era_of(BarStyle::Vista), Some(PackEra::Vista));
        assert_eq!(era_of(BarStyle::Seven), Some(PackEra::Seven));
        assert_eq!(era_of(BarStyle::Classic), None);
    }

    #[test]
    fn clicks_launch_the_eras_own_components() {
        let (p, a) = command_for(PackEra::Seven, Component::Volume, false).unwrap();
        assert!(p.ends_with("SndVol.exe") && a == ["-f"]);
        let (p, a) = command_for(PackEra::Vista, Component::Volume, true).unwrap();
        assert!(p.ends_with("SndVol.exe") && a.is_empty());
        let (p, a) = command_for(PackEra::Xp, Component::Volume, false).unwrap();
        assert!(p.ends_with("sndvol32.exe") && a == ["/t"]);
        let (p, a) = command_for(PackEra::Seven, Component::Network, false).unwrap();
        assert!(p.contains("rundll32") && a[0].contains("van.dll,RunVANW"));
        let (p, a) = command_for(PackEra::Xp, Component::Network, false).unwrap();
        assert!(p.contains("SysWOW64") && a[1].contains("ncpa.cpl"));
        for era in [PackEra::Xp, PackEra::Vista, PackEra::Seven] {
            let (_, a) = command_for(era, Component::Battery, false).unwrap();
            assert!(a[1].contains("powercfg.cpl"), "{era:?}");
        }
    }
}
