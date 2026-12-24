//! The real Explorer of Vista/7, from the person's own ISO (Athrio,
//! 2026-12-22: "Explorer real extraído da minha ISO, igual ao
//! explorer7" -- no recreated Explorer for these eras).
//!
//! The extractor (`tools/dev/extract-era-assets.py`) pulls
//! explorer.exe, its mui, shell32's mui and the Aero theme out of
//! sources/install.wim into `<data>/assets/<era>/explorer-real/`,
//! keeps the original byte for byte (`explorer-original.exe`) and
//! writes the copy that runs (`explorer.exe`) with its
//! SHLWAPI/OLE32/EXPLORERFRAME (Vista: BROWSEUI) and, when its
//! imported names fit the wrapper, DUI70 imports renamed to
//! wrp64.dll -- the explorer7 arrangement (world-windows-federation/
//! explorer7, GPL-3.0, studied read-only). Our wrp64.dll
//! (`platform/win/explorer-wrapper/`) is copied beside it here, from
//! beside the bar's own executable. It carries the compatibility
//! hooks a folder window needs (shunimpl pattern, CoCreateInstance
//! shell-class IID fixes, changed-signature ordinals, DUI70
//! InitProcessPriv, era version answers, the local aero.msstyles
//! through uxtheme's inactive-theme loader) and logs every hook to
//! `wrp64.log` beside itself. Nothing in the system is changed: no
//! shell replacement, no registry, no system file touched; the real
//! Explorer is asked only for a folder window
//! (`/separate,/root,<place>`), Bevel keeps its own bar and Start
//! menu. The HKCU `SeparateProcess` value is deliberately not
//! flipped, even temporarily: `/separate` is its per-invocation
//! equivalent, and flipping the host Explorer's value around a spawn
//! would race the person's own folder windows for no gain.
//!
//! 2026-12-24, Athrio's DIAGNOSTICO on host build 26300: the
//! wrapper attached and patched shunimpl, then the process died
//! 250 ms in with 0xC0000142 (STATUS_DLL_INIT_FAILED) before its
//! first CoCreateInstance. shunimpl.dll's DllMain returns FALSE
//! unless the global atom `FailObsoleteShellAPIs` exists (the atom
//! XP compatibility mode adds); the wrapper's pattern patch only
//! helps if it lands before that DllMain runs and still matches
//! on the host build. So the bar adds the atom itself, before the
//! spawn, and keeps it for the session -- it must stand before
//! any static DllMain in the child runs, which no code inside the
//! child can guarantee. The wrapper adds it again at attach and
//! now logs every mapped module plus each later DLL load, so a
//! repeat names its DLL.
//!
//! The 2026-12-23 real test fell back in both eras with the old
//! forwarding-only wrapper and a log that could not say why. The
//! watcher now names the exit code in hex, decodes the common
//! NTSTATUS loader failures, reads the tail of wrp64.log written by
//! this launch, and logs a named probable cause before the recreated
//! folder window opens -- never Windows 11's or 2000's Explorer in
//! silence. What only the owner's Windows can prove is named in
//! docs/windows-parity.md.

use std::path::{Path, PathBuf};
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

/// Adds the global atom shunimpl.dll requires in order to load at
/// all (see the module note, 2026-12-24). Called before every
/// real-component spawn; the atom is deliberately never deleted --
/// one session-wide atom, and deleting it while a child is still
/// initialising would reopen the 0xC0000142 failure. Adding the
/// same atom again only bumps its reference count.
pub fn ensure_obsolete_shell_atom() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let name: Vec<u16> = "FailObsoleteShellAPIs"
            .encode_utf16()
            .chain([0])
            .collect();
        // SAFETY: NUL-terminated name outlives the call.
        let atom = unsafe {
            windows_sys::Win32::System::DataExchange::GlobalAddAtomW(name.as_ptr())
        };
        if atom != 0 {
            log(&format!(
                "real Explorer/tray: FailObsoleteShellAPIs atom present \
                 (0x{atom:04X}); shunimpl.dll may load in the era's \
                 real components"
            ));
        } else {
            log(
                "real Explorer/tray: GlobalAddAtomW(FailObsoleteShellAPIs) \
                 FAILED; shunimpl.dll may refuse to load and the real \
                 component may die with 0xC0000142",
            );
        }
    });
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

/// The exit code as the log names it: hex first (NTSTATUS and
/// HRESULT codes are read in hex), the decimal beside it.
pub fn exit_code_text(code: Option<i32>) -> String {
    match code {
        Some(code) => format!("exit code 0x{:08X} ({code})", code as u32),
        None => "no exit code (killed by a signal or still unknown)".to_string(),
    }
}

/// What a process exit code means, for the failures an old Explorer
/// on a new Windows actually dies of. `None` when the code is an
/// ordinary one the wrapper log has to explain.
pub fn decode_exit_code(code: Option<i32>) -> Option<&'static str> {
    match code.map(|c| c as u32) {
        Some(0) => Some(
            "clean exit: it delegated the folder window to the already \
             running shell (the host Explorer) or handed it to another \
             process and left, instead of staying as the window",
        ),
        Some(0xC000_0135) => Some(
            "STATUS_DLL_NOT_FOUND: a DLL it imports was not found \
             (wrp64.dll missing beside it, or a renamed import the \
             pack does not carry)",
        ),
        Some(0xC000_0139) => Some(
            "STATUS_ENTRYPOINT_NOT_FOUND: an imported name or ordinal \
             does not exist in the DLL that was loaded (a renamed \
             import whose exports wrp64.dll does not carry, or a host \
             DLL that dropped the ordinal)",
        ),
        Some(0xC000_0142) => Some(
            "STATUS_DLL_INIT_FAILED: a DLL's DllMain returned FALSE \
             during load, before Explorer code ran (shunimpl.dll is \
             the known one on builds past 9200 -- it refuses without \
             the FailObsoleteShellAPIs atom, which the bar now adds \
             before the spawn; the wrapper log lists the modules \
             mapped at attach and names each later DLL load)",
        ),
        Some(0xC000_0005) => Some(
            "STATUS_ACCESS_VIOLATION: it crashed (a changed-signature \
             ordinal or shell class called the old way is the usual \
             suspect; the wrapper log's last lines name where it got)",
        ),
        Some(0xC000_007B) => Some(
            "STATUS_INVALID_IMAGE_FORMAT: a DLL of the wrong bitness or \
             a damaged copy was loaded",
        ),
        Some(0xC000_0022) => Some(
            "STATUS_ACCESS_DENIED: something it needed was refused \
             (antivirus or a locked pack folder are the usual suspects)",
        ),
        _ => None,
    }
}

/// The named probable cause of an early exit, from the exit code and
/// what this launch wrote into wrp64.log. Order matters: the most
/// specific evidence wins.
pub fn probable_cause(code: Option<i32>, wrapper_log_tail: &str) -> String {
    let tail = wrapper_log_tail;
    if !tail.contains("attach: wrp64.dll loaded") {
        return "wrp64.dll never loaded: the patched explorer.exe did not \
                reach its wrapper (import rename missing -- re-extract \
                the era ISO --, wrp64.dll blocked, or the loader died \
                before DllMain; the exit code above separates those)"
            .to_string();
    }
    if tail.contains("hook shunimpl: FAILED") {
        return "shunimpl.dll could not be neutralised (its DllMain \
                pattern was not found on this host build); that is the \
                known blocker for old Explorer on builds past 9200"
            .to_string();
    }
    if tail.contains("SysTray created") {
        return "it tried to become the shell (SysTray was created) \
                instead of opening only a folder window, and the host \
                shell already owns that role"
            .to_string();
    }
    if code == Some(0) {
        return "clean exit with the wrapper loaded: it delegated the \
                folder window to the running host shell and left \
                (check whether a host Explorer window opened); \
                /separate alone did not keep it as its own process"
            .to_string();
    }
    if tail.contains("ordinal CALLED but unresolved") {
        return "an ordinal the host DLL no longer exports was called \
                (named in the wrapper log above); it was answered \
                E_NOTIMPL, and Explorer gave up on it"
            .to_string();
    }
    if code.map(|c| c as u32) == Some(0xC000_0142) {
        let last_load = tail
            .lines()
            .rev()
            .find(|line| line.contains("dll-load "))
            .map(|line| format!(" Last DLL load named in the log: {}.", line.trim()))
            .unwrap_or_else(|| {
                " No dll-load line follows the attach, so the failing \
                 DLL was already mapped at attach -- the log's \
                 mapped-modules list is the suspect set."
                    .to_string()
            });
        return format!(
            "STATUS_DLL_INIT_FAILED (0xC0000142): a DLL's DllMain \
             returned FALSE after the wrapper attached and before \
             Explorer code ran. shunimpl.dll is the known refuser \
             (it needs the FailObsoleteShellAPIs atom, now added \
             before the spawn and at attach; the log says whether \
             the atom and the pattern patch landed).{last_load}"
        );
    }
    if !tail.contains("CoCreateInstance: first call") {
        return "it died after the wrapper attached but before its first \
                CoCreateInstance: early initialisation (DirectUI/DUI70, \
                theme load, or a shell32/explorerframe ordinal) is \
                where it stopped; the wrapper log's last hook line is \
                the frontier"
            .to_string();
    }
    if tail.contains("CoCreateInstance FAILED") {
        return "a shell class it needs could not be created on this \
                host (the failed CLSID/IID pairs are named in the \
                wrapper log above); that class needs its own \
                compatibility fix in wrp64.dll"
            .to_string();
    }
    match decode_exit_code(code) {
        Some(meaning) => meaning.to_string(),
        None => "no named cause matched; the wrapper log tail above and \
                 the exit code are the evidence to send back"
            .to_string(),
    }
}

/// The part of wrp64.log this launch wrote (from `offset`), bounded
/// to its last lines so the bar's log stays readable.
fn wrapper_log_tail(path: &Path, offset: u64) -> String {
    let Ok(bytes) = std::fs::read(path) else {
        return String::new();
    };
    let start = (offset as usize).min(bytes.len());
    let text = String::from_utf8_lossy(&bytes[start..]);
    let lines: Vec<&str> = text.lines().collect();
    let keep = lines.len().saturating_sub(40);
    lines[keep..].join("\n")
}

fn log_wrapper_tail(era: PackEra, tail: &str) {
    if tail.is_empty() {
        log(&format!(
            "real Explorer {}: wrp64.log has nothing from this launch",
            era.dir()
        ));
        return;
    }
    for line in tail.lines() {
        log(&format!("real Explorer {}: wrp64.log | {line}", era.dir()));
    }
}

/// Preflight notes worth naming before the spawn: pieces the wrapper
/// wants beside explorer.exe, and whether this pack was extracted
/// before the DUI70 rename (then the host DUI70 still gets the old
/// four-argument InitProcessPriv call).
fn preflight_notes(dir: &Path) -> Vec<String> {
    let mut notes = Vec::new();
    if !dir.join("theme").join("aero.msstyles").is_file() {
        notes.push(
            "theme/aero.msstyles is not in the pack; the folder window \
             will wear the host theme (re-extract the era ISO)"
                .to_string(),
        );
    }
    if !dir.join("en-US").join("explorer.exe.mui").is_file() {
        notes.push(
            "en-US/explorer.exe.mui is not in the pack; strings may be \
             missing (re-extract the era ISO)"
                .to_string(),
        );
    }
    if let Ok(manifest) = std::fs::read_to_string(dir.join("explorer-manifest.txt")) {
        let renamed = manifest
            .lines()
            .find(|line| line.starts_with("@renamed-imports"))
            .unwrap_or("");
        if !renamed.to_ascii_lowercase().contains("dui70") {
            let dui70 = manifest
                .lines()
                .find(|line| line.starts_with("@dui70-imports"))
                .unwrap_or("");
            if dui70.contains("not renamed") {
                notes.push(format!(
                    "DUI70 was not renamed for this edition ({dui70}); \
                     the host DUI70 gets the old four-argument \
                     InitProcessPriv call"
                ));
            } else {
                notes.push(
                    "this pack was extracted before the DUI70 rename \
                     (its manifest does not list DUI70); re-extract the \
                     era ISO so InitProcessPriv reaches the wrapper \
                     instead of the host DUI70 with a garbage fifth \
                     argument"
                        .to_string(),
                );
            }
        }
    }
    notes
}

/// The findable wrapper log for an era: `wrp64-<era>.log` in the
/// bar's data folder (beside bevel95.exe in a portable run,
/// %LOCALAPPDATA%\Bevel95 installed). Athrio could not find the
/// pack-folder wrp64.log on 2026-12-23, so the bar creates this
/// file before every launch, passes it to the wrapper as WRP64_LOG
/// (the wrapper writes every line to both places, flushed), appends
/// the exit summary itself, and shows the full path in the warning.
/// Even if wrp64.dll never loads, this file exists and says so.
pub fn wrapper_log_path(era: PackEra) -> PathBuf {
    crate::log::data_dir().join(format!("wrp64-{}.log", era.dir()))
}

/// Creates/appends the launch header in the findable log and returns
/// (path, offset where this launch's wrapper lines will start).
pub fn begin_wrapper_log(era: PackEra, what: &str) -> (PathBuf, u64) {
    use std::io::Write;
    let path = wrapper_log_path(era);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let offset = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(
            f,
            "frontier: bar launching {what} (era {}); wrapper lines follow, \
             flushed one by one; no wrapper line after this means \
             wrp64.dll never loaded",
            era.dir()
        );
        let _ = f.sync_all();
    }
    (path, offset)
}

/// Appends the bar's own exit summary to the findable log, so the
/// one file Athrio sends back carries launch, frontier and verdict.
pub fn finish_wrapper_log(path: &Path, summary: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "frontier: bar verdict: {summary}");
        let _ = f.sync_all();
    }
}

/// A visible warning when a real component falls back recreated
/// (Athrio, 2026-12-23): never silent. Names the cause and asks for
/// DIAGNOSTICO.bat's output, which captures wrp64.log and the exit
/// code. Runs on the watcher thread; MessageBoxW pumps its own loop.
pub fn warn_fallback(what: &str, cause: &str, log_path: Option<&Path>) {
    let log_line = match log_path {
        Some(path) => format!(
            "\n\nLog completo (mande este arquivo):\n{}\n\
             Full log (send this file):\n{}",
            path.display(),
            path.display()
        ),
        None => String::new(),
    };
    let text = format!(
        "O componente real da era nao ficou de pe e a janela recriada          abriu como reserva nomeada -- nao e o componente real.\n\n         {what}\nCausa provavel: {cause}{log_line}\n\n         Ou rode o DIAGNOSTICO.bat: ele gera um unico arquivo          BevelFrutivia-DIAGNOSTICO.txt na Area de Trabalho e abre a          pasta dele.\n\n         The era's real component did not stay up and the recreated          window opened as the named fallback."
    );
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let title: Vec<u16> = "Bevel Frutivia -- componente real / real component"
        .encode_utf16()
        .chain([0])
        .collect();
    // SAFETY: NUL-terminated buffers outlive the call; no owner window.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
            std::ptr::null_mut(),
            wide.as_ptr(),
            title.as_ptr(),
            windows_sys::Win32::UI::WindowsAndMessaging::MB_OK
                | windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONWARNING
                | windows_sys::Win32::UI::WindowsAndMessaging::MB_SETFOREGROUND,
        );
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
    for note in preflight_notes(&dir) {
        log(&format!("real Explorer {}: {note}", era.dir()));
    }
    // The findable log in the data folder, created before the spawn
    // so it exists even if wrp64.dll never loads; the wrapper also
    // keeps writing wrp64.log beside itself in the pack.
    let (wrapper_log, log_offset) =
        begin_wrapper_log(era, &format!("real Explorer {}", era.dir()));
    // Before the spawn, not inside the child: the atom must stand
    // before shunimpl's static DllMain runs in the child.
    ensure_obsolete_shell_atom();
    let exe = dir.join("explorer.exe");
    match std::process::Command::new(&exe)
        .arg(argument_for(id))
        .current_dir(&dir)
        .env("WRP64_ERA", era.dir())
        .env("WRP64_LOG", &wrapper_log)
        .spawn()
    {
        Ok(mut child) => {
            log(&format!(
                "real Explorer {}: started from the extracted ISO copy \
                 (pid {})",
                era.dir(),
                child.id()
            ));
            let fallback_id = id.to_string();
            std::thread::spawn(move || {
                // Poll through the first seconds: a loader failure is
                // instant, delegation is quick, a folder window that
                // is still up after the window is the real thing.
                let mut waited = Duration::ZERO;
                let step = Duration::from_millis(250);
                let limit = Duration::from_millis(6000);
                loop {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            let code = status.code();
                            let tail = wrapper_log_tail(&wrapper_log, log_offset);
                            log(&format!(
                                "real Explorer {}: exited at once after \
                                 {} ms, {}",
                                era.dir(),
                                waited.as_millis(),
                                exit_code_text(code)
                            ));
                            if let Some(meaning) = decode_exit_code(code) {
                                log(&format!(
                                    "real Explorer {}: {meaning}",
                                    era.dir()
                                ));
                            }
                            log_wrapper_tail(era, &tail);
                            log(&format!(
                                "real Explorer {}: probable cause: {}; the \
                                 recreated folder window opens instead",
                                era.dir(),
                                probable_cause(code, &tail)
                            ));
                            finish_wrapper_log(
                                &wrapper_log,
                                &format!(
                                    "exited after {} ms, {}; probable cause: {}",
                                    waited.as_millis(),
                                    exit_code_text(code),
                                    probable_cause(code, &tail)
                                ),
                            );
                            warn_fallback(
                                &format!(
                                    "Explorer real {} / real Explorer {}",
                                    era.dir(),
                                    era.dir()
                                ),
                                &probable_cause(code, &tail),
                                Some(&wrapper_log),
                            );
                            crate::desktop::open_in_recreated_folder_window(&fallback_id);
                            return;
                        }
                        Ok(None) => {
                            if waited >= limit {
                                let tail =
                                    wrapper_log_tail(&wrapper_log, log_offset);
                                log(&format!(
                                    "real Explorer {}: still running after \
                                     {} ms; the folder window is its own",
                                    era.dir(),
                                    waited.as_millis()
                                ));
                                log_wrapper_tail(era, &tail);
                                return;
                            }
                            std::thread::sleep(step);
                            waited += step;
                        }
                        Err(e) => {
                            log(&format!(
                                "real Explorer {}: wait failed ({e})",
                                era.dir()
                            ));
                            return;
                        }
                    }
                }
            });
            true
        }
        Err(e) => {
            finish_wrapper_log(
                &wrapper_log,
                &format!("could not start ({e}); wrapper never ran"),
            );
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

    #[test]
    fn exit_codes_are_named_in_hex_and_decoded() {
        assert_eq!(
            exit_code_text(Some(0xC000_0135u32 as i32)),
            "exit code 0xC0000135 (-1073741515)"
        );
        assert!(decode_exit_code(Some(0)).unwrap().contains("delegated"));
        assert!(decode_exit_code(Some(0xC000_0135u32 as i32))
            .unwrap()
            .contains("STATUS_DLL_NOT_FOUND"));
        assert!(decode_exit_code(Some(0xC000_0139u32 as i32))
            .unwrap()
            .contains("STATUS_ENTRYPOINT_NOT_FOUND"));
        assert!(decode_exit_code(Some(0xC000_0142u32 as i32))
            .unwrap()
            .contains("STATUS_DLL_INIT_FAILED"));
        assert_eq!(decode_exit_code(Some(1)), None);
        assert_eq!(decode_exit_code(None), None);
    }

    #[test]
    fn probable_cause_reads_the_wrapper_log() {
        // No attach line: the wrapper never loaded.
        assert!(probable_cause(Some(0xC000_0135u32 as i32), "")
            .contains("never loaded"));
        // Attach, then a clean exit: delegation to the host shell.
        let attached = "attach: wrp64.dll loaded into explorer.exe\n";
        assert!(probable_cause(Some(0), attached).contains("delegated"));
        // Attach but no COM yet: early initialisation.
        assert!(probable_cause(Some(0xC000_0005u32 as i32), attached)
            .contains("before its first CoCreateInstance"));
        // Unresolved ordinal beats the generic readings.
        let unresolved = format!(
            "{attached}ordinal CALLED but unresolved: @999 answered E_NOTIMPL\n"
        );
        assert!(probable_cause(Some(1), &unresolved).contains("ordinal"));
        // 0xC0000142 after attach: DLL init failed, named as such
        // with the last dll-load line when the log has one.
        let dll_init = format!(
            "{attached}frontier: dll-load shunimpl.dll at 0x1\n"
        );
        let cause = probable_cause(Some(0xC000_0142u32 as i32), &dll_init);
        assert!(cause.contains("STATUS_DLL_INIT_FAILED"), "{cause}");
        assert!(cause.contains("FailObsoleteShellAPIs"), "{cause}");
        assert!(cause.contains("shunimpl.dll"), "{cause}");
        // A failed shell class after COM started.
        let failed = format!(
            "{attached}CoCreateInstance: first call reached the wrapper\n\
             CoCreateInstance FAILED hr=0x80040154 clsid={{x}} iid={{y}}\n"
        );
        assert!(probable_cause(Some(1), &failed).contains("shell class"));
    }
}
