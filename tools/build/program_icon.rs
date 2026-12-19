//! Cargo build script for the Windows programs. The MSVC linker accepts a .res
//! alongside its object files, and the GNU linker accepts the same .res turned
//! into a COFF object by windres (mingw-w64's resource compiler; without one
//! in reach the GNU build goes on without the resource, as it did before
//! 2026-12-17, when a GNU test package reached a real Windows PC with no
//! icon, no version information and no manifest at all), so a plain cargo
//! build embeds, in every program:
//! - the icons from the core;
//! - the version information Windows shows in a file's Properties > Details (file and product
//!   version from the workspace version, the product name, the publisher, a plain description,
//!   the file's own name), which scanners count against a file when it is missing;
//! - an application manifest: run as the person who started it (`asInvoker`), and written for
//!   Windows 10 and 11. It says nothing about DPI: every program sets its DPI awareness itself
//!   (`SetProcessDpiAwarenessContext`), at the moment it chooses, and a manifest that said it too
//!   would change that moment (and make the call fail).
//!
//! The .res is written by hand, byte by byte: no resource compiler is needed, and the same source
//! gives the same bytes. `platform/tests/program_icon.rs` checks what each built program carries.

use bevel_core::bevel_icon;
use bevel_core::calculator;
use bevel_core::fb::Icon;
use bevel_core::icons::{WIN95_HELP, WIN95_SMALL_HELP};
use bevel_core::minefield::art;
use bevel_core::solitaire;
use bevel_core::theme::Era;
use std::{env, fs, path::PathBuf};

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
const RT_MANIFEST: u16 = 24;
/// The publisher every program names (the public project's account).
const COMPANY: &str = "madkmedia";
/// The application manifest, the same for every program (see the top of this file).
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <!-- Windows 10 and Windows 11 -->
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
</assembly>
"#;

/// What each program is, in plain words (the version information's FileDescription).
fn description(program: &str) -> &'static str {
    match program {
        "bevel95" => "Bevel95 taskbar and Start menu",
        "bevel-help" => "Bevel95 Help viewer",
        "minefield" => "Bevel95 Minesweeper",
        "solitaire" => "Bevel95 Solitaire",
        "hearts" => "Bevel95 Hearts",
        "calculator" => "Bevel95 Calculator",
        "folders" => "Bevel95 folder windows",
        "explorer-web" => "Bevel95 web browser",
        "paint" => "Bevel95 Paint",
        "notepad" => "Bevel95 Notepad",
        "mail" => "Bevel95 mail reader",
        "progman" => "Bevel95 Program Manager",
        "control-panel" => "Bevel Frutivia Control Panel",
        "screensaver" => "Bevel Frutivia Screen Saver",
        "sticky-notes" => "Bevel Frutivia Sticky Notes",
        "task-manager" => "Bevel Frutivia Task Manager",
        "msconfig" => "Bevel Frutivia System Configuration",
        "wordpad" => "Bevel Frutivia WordPad",
        "freecell" => "Bevel Frutivia FreeCell",
        "mahjong" => "Bevel Frutivia Mahjong Titans",
        "pinball" => "Bevel Frutivia 3D Pinball",
        "spider" => "Bevel Frutivia Spider Solitaire",
        "chess" => "Bevel Frutivia Chess Titans",
        "purble" => "Bevel Frutivia Purble Place",
        "games-explorer" => "Bevel Frutivia Games Explorer",
        "inkball" => "Bevel Frutivia InkBall",
        "restore-taskbar" => "Bevel95 Restore Windows taskbar",
        _ => panic!("no description for {program}"),
    }
}
const SIZES: [usize; 5] = [16, 32, 48, 64, 256];

fn main() {
    println!("cargo:rerun-if-changed=../../tools/build/program_icon.rs");
    // The build stamp is needed on every Windows target (restore-taskbar reads it with
    // env!); only the .res resource below is MSVC-only.
    if env::var("CARGO_PKG_NAME").as_deref() == Ok("restore-taskbar") {
        build_stamp();
    }
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env != "msvc" && target_env != "gnu" {
        return;
    }
    let program = env::var("CARGO_PKG_NAME").unwrap();
    let (small, large) = match program.as_str() {
        // restore-taskbar.exe wears the bar's own silver B: the desktop's exit shortcut points at it
        // and keeps the picture it always had.
        "bevel95" | "restore-taskbar" => (bevel_icon::icon(16), bevel_icon::icon(32)),
        "bevel-help" => (WIN95_SMALL_HELP.icon(), WIN95_HELP.icon()),
        "minefield" => (art::icon(Era::Win95, 16), art::icon(Era::Win95, 32)),
        "solitaire" => (solitaire::art::icon(Era::Win95, 16), solitaire::art::icon(Era::Win95, 32)),
        // Hearts: MSHEARTS.EXE's ICON 1 (32x32, 16 colors) and the 16 Windows 98 drew from it.
        "hearts" => (bevel_core::hearts::art::icon(Era::Win95, 16), bevel_core::hearts::art::icon(Era::Win95, 32)),
        "calculator" => (calculator::art::icon(Era::Win95, 16), calculator::art::icon(Era::Win95, 32)),
        "folders" => (
            bevel_core::folder::art::small(Era::Win95, bevel_core::folder::art::Small::Folder),
            bevel_core::desktop_art::picture(Era::Win95, bevel_core::desktop_art::Art::Folder, false, 0).unwrap(),
        ),
        // Internet Explorer's own 4-bit 16x16 and 32x32 pictures (Windows 98's IEXPLORE.EXE).
        "explorer-web" => bevel_core::web::art::exe_icon(),
        // Paint's pencil cup, its 4-bit 16x16 and 32x32 pictures (Windows 98's MSPAINT.EXE, group 2).
        "paint" => (bevel_core::paint_app::art::icon(16), bevel_core::paint_app::art::icon(32)),
        // Notepad's notepad, its 4-bit 16x16 and 32x32 pictures (Windows 98's NOTEPAD.EXE, group 1).
        "notepad" => (bevel_core::notepad::icon(16), bevel_core::notepad::icon(32)),
        // Outlook Express's envelope, its 4-bit 16x16 and 32x32 pictures (Windows 98's MSIMN.EXE, group 2).
        "mail" => (bevel_core::mail::file_icon(16), bevel_core::mail::file_icon(32)),
        // Program Manager: 3.1's PROGMAN.EXE picture (32x32, 16 colors) and the 16 made from it.
        "progman" => {
            let big = bevel_core::win31::program_picture("program/progman").expect("3.1's Program Manager picture");
            (bevel_core::win31::desktop::nearest_sixteen(&big.downscaled(16)), big)
        }
        "control-panel" => (bevel_core::control_panel::program_icon(16), bevel_core::control_panel::program_icon(32)),
        "screensaver" => (bevel_core::display::saver::program_icon(16), bevel_core::display::saver::program_icon(32)),
        "sticky-notes" => (bevel_core::sticky_notes::program_icon(16), bevel_core::sticky_notes::program_icon(32)),
        "task-manager" => (bevel_core::task_manager::program_icon(16), bevel_core::task_manager::program_icon(32)),
        "msconfig" => (bevel_core::msconfig::program_icon(16), bevel_core::msconfig::program_icon(32)),
        "wordpad" => (bevel_core::wordpad::program_icon(16), bevel_core::wordpad::program_icon(32)),
        "freecell" => (bevel_core::freecell::window::program_icon(16), bevel_core::freecell::window::program_icon(32)),
        "mahjong" => (bevel_core::mahjong::window::program_icon(16), bevel_core::mahjong::window::program_icon(32)),
        "pinball" => (bevel_core::pinball::window::program_icon(16), bevel_core::pinball::window::program_icon(32)),
        "spider" => (bevel_core::spider::window::program_icon(16), bevel_core::spider::window::program_icon(32)),
        "chess" => (bevel_core::chess::window::program_icon(16), bevel_core::chess::window::program_icon(32)),
        "purble" => (bevel_core::purble::window::program_icon(16), bevel_core::purble::window::program_icon(32)),
        "games-explorer" => (bevel_core::games_explorer::program_icon(16), bevel_core::games_explorer::program_icon(32)),
        "inkball" => (bevel_core::inkball::window::program_icon(16), bevel_core::inkball::window::program_icon(32)),
        _ => panic!("no executable icon for {program}"),
    };

    let mut res = Vec::new();
    resource(&mut res, 0, 0, 0, &[]); // The Win32 .res signature is an empty resource.
    let mut group = Vec::from([0, 0, 1, 0]); // GRPICONDIR: reserved, type ICON
    group.extend_from_slice(&(SIZES.len() as u16).to_le_bytes());
    for (i, size) in SIZES.into_iter().enumerate() {
        let source = if size.is_multiple_of(32) { &large } else { &small };
        let (image, bits) = bitmap(source, size);
        let id = (i + 1) as u16;
        resource(&mut res, RT_ICON, id, 0x1010, &image);
        // A group entry names its RT_ICON. Zero in a dimension byte means 256.
        group.extend_from_slice(&[size as u8, size as u8, if bits == 4 { 16 } else { 0 }, 0]);
        group.extend_from_slice(&1u16.to_le_bytes()); // planes
        group.extend_from_slice(&bits.to_le_bytes()); // bits per pixel
        group.extend_from_slice(&(image.len() as u32).to_le_bytes());
        group.extend_from_slice(&id.to_le_bytes());
    }
    resource(&mut res, RT_GROUP_ICON, 1, 0x1030, &group);
    resource(&mut res, RT_VERSION, 1, 0x0030, &version_info(&program));
    // ID 1: the manifest Windows reads when it starts the program.
    resource(&mut res, RT_MANIFEST, 1, 0x0030, MANIFEST.as_bytes());
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let path = out_dir.join("program-icon.res");
    fs::write(&path, res).expect("write executable icon resource");
    if target_env == "msvc" {
        println!("cargo:rustc-link-arg-bin={program}={}", path.display());
        return;
    }
    // GNU: the linker takes objects, not .res files, so windres turns the .res
    // into one. $WINDRES names it when it is not on PATH under a usual name.
    // No windres, or one that refuses: the build goes on without the resource
    // and says so, instead of failing a build that worked before.
    let object = out_dir.join("program-icon.o");
    let named = env::var_os("WINDRES").map(PathBuf::from);
    let candidates: Vec<PathBuf> = named
        .into_iter()
        .chain(["x86_64-w64-mingw32-windres", "windres"].into_iter().map(PathBuf::from))
        .collect();
    for windres in candidates {
        let done = quiet::command(&windres)
            .args(["--input-format=res", "--output-format=coff", "-i"])
            .arg(&path)
            .arg("-o")
            .arg(&object)
            .output();
        if matches!(&done, Ok(out) if out.status.success()) && object.is_file() {
            println!("cargo:rustc-link-arg-bin={program}={}", object.display());
            return;
        }
    }
    println!("cargo:warning={program}: no windres in reach, so this GNU build carries no icon, version information or manifest");
}

// Every process started without a window (`platform/winkit/src/quiet.rs`, as winkit's build script).
#[path = "../../platform/winkit/src/quiet.rs"]
#[allow(dead_code)]
mod quiet;

/// The commit and its time for the build stamp of restore-taskbar.exe, the one program without
/// `bevel-winkit` (whose build script does this for every other program): `BEVEL95_BUILD` and
/// `BEVEL95_BUILD_TIME`, "unknown" and 0 without git, asked again when the commit changes.
fn build_stamp() {
    let dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let git = |args: &[&str]| -> Option<String> {
        let out = quiet::command("git").arg("-C").arg(&dir).args(args).output().ok()?;
        let text = String::from_utf8(out.stdout).ok()?.trim().to_string();
        (out.status.success() && !text.is_empty()).then_some(text)
    };
    let build = git(&["rev-parse", "--short=7", "HEAD"]).unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=BEVEL95_BUILD={build}");
    let time = git(&["log", "-1", "--format=%ct"]).filter(|t| t.bytes().all(|b| b.is_ascii_digit()));
    println!("cargo:rustc-env=BEVEL95_BUILD_TIME={}", time.unwrap_or_else(|| "0".to_string()));
    if let Some(git_dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        let git_dir = PathBuf::from(git_dir);
        for file in ["HEAD", "index"] {
            println!("cargo:rerun-if-changed={}", git_dir.join(file).display());
        }
        if let Some(head) = git(&["symbolic-ref", "-q", "HEAD"]) {
            println!("cargo:rerun-if-changed={}", git_dir.join(head).display());
        }
    }
}

/// The VS_VERSIONINFO block: the fixed numbers, then the strings in US English, Unicode.
fn version_info(program: &str) -> Vec<u8> {
    let part = |name: &str| -> u16 { env::var(name).unwrap().parse().expect("a version number") };
    let (major, minor, patch) = (part("CARGO_PKG_VERSION_MAJOR"), part("CARGO_PKG_VERSION_MINOR"), part("CARGO_PKG_VERSION_PATCH"));
    let version = format!("{major}.{minor}.{patch}.0");
    let file = format!("{program}.exe");
    let high = (u32::from(major) << 16) | u32::from(minor);
    let low = u32::from(patch) << 16;

    let mut fixed = Vec::new(); // VS_FIXEDFILEINFO
    for value in [
        0xfeef_04bd, // signature
        0x0001_0000, // structure version
        high,        // file version
        low,
        high, // product version
        low,
        0x3f,        // flags mask
        0,           // flags
        0x0004_0004, // VOS_NT_WINDOWS32
        1,           // VFT_APP
        0,           // subtype
        0,           // date
        0,
    ] {
        fixed.extend_from_slice(&value.to_le_bytes());
    }

    let strings: Vec<Vec<u8>> = [
        ("CompanyName", COMPANY),
        ("FileDescription", description(program)),
        ("FileVersion", version.as_str()),
        ("InternalName", file.as_str()),
        ("OriginalFilename", file.as_str()),
        ("ProductName", "Bevel95"),
        ("ProductVersion", version.as_str()),
    ]
    .into_iter()
    .map(|(key, value)| {
        let text: Vec<u8> = value.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        version_node(key, (text.len() / 2) as u16, 1, &text, &[])
    })
    .collect();
    let table = version_node("040904B0", 0, 1, &[], &strings); // US English, Unicode
    let string_info = version_node("StringFileInfo", 0, 1, &[], &[table]);
    let translation = version_node("Translation", 4, 0, &0x04b0_0409u32.to_le_bytes(), &[]);
    let var_info = version_node("VarFileInfo", 0, 1, &[], &[translation]);
    version_node("VS_VERSION_INFO", fixed.len() as u16, 0, &fixed, &[string_info, var_info])
}

/// One block of the version information: its length, the value's length (in words for text),
/// its type (1 text, 0 binary), its key, then its value and its children, each on a 4-byte boundary.
fn version_node(key: &str, value_len: u16, kind: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0, 0];
    out.extend_from_slice(&value_len.to_le_bytes());
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend(key.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    out.resize(out.len().next_multiple_of(4), 0);
    out.extend_from_slice(value);
    for child in children {
        out.resize(out.len().next_multiple_of(4), 0);
        out.extend_from_slice(child);
    }
    let len = out.len() as u16;
    out[..2].copy_from_slice(&len.to_le_bytes());
    out
}

/// A Win32 resource with numeric type and name, neutral language, and DWORD alignment.
fn resource(out: &mut Vec<u8>, kind: u16, id: u16, flags: u16, data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes()); // header size for numeric identifiers
    for word in [0xffff, kind, 0xffff, id] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes()); // data version
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&[0; 10]); // language, version, characteristics
    out.extend_from_slice(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

/// An icon DIB has a bottom-up color bitmap followed by a 1-bit transparency mask.
/// The programs' icons have fully opaque or transparent pixels. Most fit a
/// 16-color palette (4 bits); the richer ones (Chess Titans' piece, found
/// 2026-12-17 when the GNU build first ran this script) take a 256-color
/// palette (8 bits), their colors rounded down a channel step at a time
/// until they fit — the same source gives the same bytes either way.
fn bitmap(icon: &Icon, size: usize) -> (Vec<u8>, u16) {
    let side = icon.width as usize;
    assert_eq!(icon.height, icon.width);
    assert!(size.is_multiple_of(side));
    let scale = size / side;
    // Round each channel to `keep` bits until at most 256 colors stand.
    let mut keep = 8u32;
    let (palette, rounded) = loop {
        let mask = if keep == 8 { 0x00ff_ffff } else { let m = (0xffu32 << (8 - keep)) & 0xff; (m << 16) | (m << 8) | m };
        let rounded: Vec<u32> = icon.pixels.iter().map(|&p| p & mask).collect();
        let mut palette: Vec<u32> = rounded.clone();
        palette.sort_unstable();
        palette.dedup();
        if palette.len() <= 256 || keep == 1 {
            break (palette, rounded);
        }
        keep -= 1;
    };
    let bits: u16 = if palette.len() <= 16 { 4 } else { 8 };
    let entries = if bits == 4 { 16 } else { 256 };

    let mut data = Vec::new();
    data.extend_from_slice(&40u32.to_le_bytes()); // BITMAPINFOHEADER
    data.extend_from_slice(&(size as u32).to_le_bytes());
    data.extend_from_slice(&(2 * size as u32).to_le_bytes()); // includes the mask
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&bits.to_le_bytes());
    data.extend_from_slice(&[0; 24]); // uncompressed, full color table
    for i in 0..entries {
        data.extend_from_slice(&palette.get(i).copied().unwrap_or(0).to_le_bytes());
    }
    let color_stride = if bits == 4 { size.div_ceil(8) * 4 } else { size.div_ceil(4) * 4 };
    let mask_stride = size.div_ceil(32) * 4;
    let color_start = data.len();
    let mask_start = color_start + color_stride * size;
    data.resize(mask_start + mask_stride * size, 0);
    for y in 0..size {
        let row = size - 1 - y;
        for x in 0..size {
            let at = (y / scale) * side + x / scale;
            if icon.pixels[at] >> 24 == 0 {
                data[mask_start + row * mask_stride + x / 8] |= 0x80 >> (x % 8);
            } else {
                let index = palette.binary_search(&rounded[at]).unwrap() as u8;
                if bits == 4 {
                    data[color_start + row * color_stride + x / 2] |= if x % 2 == 0 { index << 4 } else { index };
                } else {
                    data[color_start + row * color_stride + x] = index;
                }
            }
        }
    }
    (data, bits)
}
