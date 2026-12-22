//! The ISO request on Linux (lot 12): `--setup-isos` asks for the
//! person's Windows ISOs era by era (file picker when the desktop
//! has one, a typed path otherwise), builds each era pack locally
//! with the embedded extractor, and remembers the answer so the
//! request stands once. The ISO is read only, nothing is sent
//! anywhere, no password is asked. The Frutivia flavor never runs
//! this (the module is generic-build only).

use std::io::Write;
use std::path::PathBuf;

use bevel_core::era_assets::PackEra;
use bevel_core::iso_request::{EraState, Request};

/// The extractor, embedded so the pack builds with no other file.
const EXTRACTOR: &str = include_str!("../../../tools/dev/extract-era-assets.py");

pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(dir).join("bevel-frutivia");
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join(".local/share/bevel-frutivia")
}

pub fn assets_dir() -> PathBuf {
    data_dir().join("assets")
}

fn ready_eras() -> Vec<PackEra> {
    bevel_core::iso_request::ERAS
        .into_iter()
        .filter(|era| assets_dir().join(era.dir()).join("manifest.txt").is_file())
        .collect()
}

/// Ready packs switched off (unticked) last time.
fn switched_off_eras() -> Vec<PackEra> {
    ready_eras()
        .into_iter()
        .filter(|era| assets_dir().join(era.dir()).join("disabled").is_file())
        .collect()
}

/// Whether the first-run request still stands: no pack for some era
/// and the person has not answered it yet.
pub fn request_stands() -> bool {
    !data_dir().join("iso-setup-done").is_file() && Request::new(&ready_eras()).needed()
}

fn pick_iso(title: &str) -> Option<String> {
    for (program, args) in [
        ("zenity", vec!["--file-selection", "--title", title, "--file-filter=ISO images | *.iso *.ISO"]),
        ("kdialog", vec!["--getopenfilename", ".", "*.iso *.ISO|ISO images", "--title", title]),
    ] {
        if let Ok(out) = std::process::Command::new(program).args(&args).output()
            && out.status.success()
        {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !path.is_empty() {
                return Some(path);
            }
        }
    }
    print!("{title} — path to the ISO (empty to skip): ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_ok() {
        let path = line.trim().trim_matches('"').to_string();
        if !path.is_empty() {
            return Some(path);
        }
    }
    None
}

fn era_title(era: PackEra) -> &'static str {
    match era {
        PackEra::Win31 => "Windows 3.1",
        PackEra::Win95 => "Windows 95",
        PackEra::Win98 => "Windows 98",
        PackEra::Win2000 => "Windows 2000",
        PackEra::Xp => "Windows XP",
        PackEra::Vista => "Windows Vista",
        PackEra::Seven => "Windows 7",
    }
}

/// Opens the request from the running bar (its right-click menu): this
/// same program with `--setup-isos`, detached; the bar watches the pack
/// manifests and reloads the era when the build lands.
pub fn spawn_request() {
    match std::env::current_exe() {
        Ok(exe) => match std::process::Command::new(exe).arg("--setup-isos").spawn() {
            Ok(_) => println!("ISO request opened (add or replace an era's ISO)"),
            Err(e) => println!("ISO request could not open: {e}; run `bevel-linux --setup-isos`"),
        },
        Err(e) => println!("ISO request could not open: {e}; run `bevel-linux --setup-isos`"),
    }
}

/// Runs the request: explanation, one picker per era without a pack,
/// local builds, the reduced mode named plainly for what is skipped.
pub fn run() -> Result<(), String> {
    let mut request = Request::with_switched_off(&ready_eras(), &switched_off_eras());
    println!("Bring your Windows ISOs");
    println!("Bevel Frutivia is faithful to each era with the icons, sounds, wallpapers,");
    println!("logon screens and window dress from your own Windows ISO. Each pack is");
    println!("built on this computer, the ISO is only read, and nothing is sent");
    println!("anywhere. Without an ISO an era still runs in a reduced mode.");
    println!("For perfect fidelity use the best editions, the tested ones:");
    println!("  Windows 3.11 for Workgroups, Windows 95 OSR 2.5, Windows 98 Second");
    println!("  Edition, Windows 2000 Professional SP4, Windows XP Professional SP3,");
    println!("  Windows Vista Ultimate SP2 x64, Windows 7 Ultimate SP1 x64.");
    println!("Other editions may build only a partial pack.");
    println!("Para fidelidade perfeita, use as melhores edições, as testadas acima;");
    println!("outras edições podem montar só um pacote parcial.");
    println!("Go with all the ISOs you have, or only a chosen quantity -- even");
    println!("just one: pick an ISO for each era you want, skip the rest.");
    println!("Leve todas as ISOs que tiver, ou só uma quantidade escolhida --");
    println!("nem que seja uma só: escolha a ISO de cada era que quiser.");
    for (era, state) in request.eras.clone() {
        if state == EraState::Ready {
            // At any time (Athrio, 2026-12-21): a ready era's ISO can be
            // replaced; empty keeps the pack that stands.
            if request.is_included(era) {
                println!("{}: pack ready — this era is faithful", era_title(era));
            } else {
                println!("{}: pack ready but switched off (pick its ISO to use it again)", era_title(era));
            }
            if let Some(path) = pick_iso(&format!("{} ISO (replace)", era_title(era))) {
                request.choose(era, path);
            }
            continue;
        }
        if let Some(path) = pick_iso(&format!("{} ISO", era_title(era))) {
            request.choose(era, path);
        } else {
            println!("{}: skipped (reduced mode for this era)", era_title(era));
        }
    }
    if !request.chosen().is_empty() {
        std::fs::create_dir_all(assets_dir()).map_err(|e| format!("cannot make {}: {e}", assets_dir().display()))?;
        let script = data_dir().join("extract-era-assets.py");
        std::fs::write(&script, EXTRACTOR).map_err(|e| format!("cannot write {}: {e}", script.display()))?;
        for (era, iso) in request.chosen().into_iter().map(|(e, p)| (e, p.to_string())).collect::<Vec<_>>() {
            println!("{}: building the pack from {} …", era_title(era), iso);
            request.building(era);
            let result = std::process::Command::new("python3")
                .arg("-u")
                .arg(&script)
                .args(["--era", era.dir(), "--iso", &iso, "--out"])
                .arg(assets_dir())
                .stdin(std::process::Stdio::null())
                .output();
            let outcome = match result {
                Ok(out) => {
                    print!("{}", String::from_utf8_lossy(&out.stdout));
                    eprint!("{}", String::from_utf8_lossy(&out.stderr));
                    if out.status.success() {
                        Ok(())
                    } else {
                        // The extractor's clear ERROR sentence, never a
                        // bare exit code (Athrio's 2026-12-21 test).
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        Err(stderr
                            .lines()
                            .rev()
                            .map(str::trim)
                            .find(|l| l.starts_with("ERROR:"))
                            .map(|l| l.trim_start_matches("ERROR:").trim().to_string())
                            .unwrap_or_else(|| format!("extractor exited with {}", out.status)))
                    }
                }
                Err(e) => Err(format!("cannot run python3: {e}")),
            };
            if let Err(words) = &outcome {
                eprintln!("{}: could not build: {words}", era_title(era));
            }
            if outcome.is_ok() {
                let _ = std::fs::remove_file(assets_dir().join(era.dir()).join("disabled"));
            }
            request.built(era, outcome);
        }
    }
    std::fs::create_dir_all(data_dir()).map_err(|e| format!("cannot make {}: {e}", data_dir().display()))?;
    std::fs::write(data_dir().join("iso-setup-done"), "answered; run bevel-linux --setup-isos to ask again\n")
        .map_err(|e| format!("cannot remember the answer: {e}"))?;
    let ready: Vec<&str> = request
        .included_ready()
        .iter()
        .map(|era| era_title(*era))
        .collect();
    println!(
        "Continuing with {} selected ISO(s); faithful eras: {}",
        request.selected_count(),
        if ready.is_empty() { "none yet (reduced mode)".into() } else { ready.join(", ") }
    );
    // The last ISO picked is the active era. The running bar reloads
    // its pack live; wearing a different look on Linux still takes
    // starting the bar in that era (named, not faked).
    if let Some(active) = request.active_era() {
        let slug = match active {
            PackEra::Win31 => "win95",
            PackEra::Win95 => "win95",
            PackEra::Win98 => "win98",
            PackEra::Win2000 => "win2000",
            PackEra::Xp => "winxp",
            PackEra::Vista => "vista",
            PackEra::Seven => "win7",
        };
        println!(
            "Active era: {} -- start the bar with `bevel-linux --era {slug}` to wear it; \
             a running bar reloads its pack at once.",
            era_title(active)
        );
    }
    Ok(())
}
