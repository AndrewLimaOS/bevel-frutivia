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

    /// The look this pack era is worn as: choosing the era's ISO applies
    /// this look at once (Athrio, 2026-12-22: picking ISOs changed
    /// nothing). The inverse of `of`.
    pub const fn look(self) -> (Era, BarStyle) {
        match self {
            PackEra::Win31 => (Era::Win95, BarStyle::Win31),
            PackEra::Win95 => (Era::Win95, BarStyle::Classic),
            PackEra::Win98 => (Era::Win98, BarStyle::Classic),
            PackEra::Win2000 => (Era::Win2000, BarStyle::Classic),
            PackEra::Xp => (Era::Win2000, BarStyle::Xp),
            PackEra::Vista => (Era::Win2000, BarStyle::Vista),
            PackEra::Seven => (Era::Win2000, BarStyle::Seven),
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
    edition: Option<String>,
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

    /// The edition the extractor recognized on the medium (the best official
    /// edition of the era, or "unrecognized"); recorded, never gating.
    pub fn edition(&self) -> Option<&str> {
        self.edition.as_deref()
    }

    /// Every name the manifest maps to a file.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|(n, _)| n.as_str())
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
        if key == "@edition" {
            if value.is_empty() || value.len() > 128 {
                warn("the edition is a short name");
            } else {
                manifest.edition = Some(value.to_string());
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

/// The era's classic default wallpaper, in every era 3.1 to 7
/// (Arcade on 3.11, Clouds on 95/98, the Windows 2000 logo bitmap,
/// Bliss on XP, the aurora on Vista, img0 on 7): extracted from the
/// person's ISO and applied on the era's own desktop at the start.
pub const WALLPAPER_DEFAULT: &str = "wallpaper/default";
/// The navigation click (XP's and 98's start sound; Vista/7's navigation start).
pub const SOUND_NAVIGATE: &str = "sounds/navigate";
/// Emptying the Recycle Bin (98/XP/Vista/7 packs; 95 and 3.1 shipped no such
/// sound file, so their packs have none and emptying is silent there).
pub const SOUND_EMPTY_RECYCLE_BIN: &str = "sounds/empty-recycle-bin";
/// A menu command chosen (XP's pack; the other eras shipped no such file).
pub const SOUND_MENU_COMMAND: &str = "sounds/menu-command";
/// The era's startup sound, played when the bar starts in that era
/// (Athrio, 2026-12-21: everything from the ISO, used as soon as
/// extracted). Eras whose pack has none stay silent.
pub const SOUND_STARTUP: &str = "sounds/startup";
/// The pack cursors our own windows ask for by pointer shape.
pub const CURSOR_NORMAL: &str = "cursors/normal";
pub const CURSOR_TEXT: &str = "cursors/text";
pub const CURSOR_LINK: &str = "cursors/link";
pub const CURSOR_HORIZONTAL: &str = "cursors/horizontal";

/// Host sound events (Athrio, 2026-12-22: the era's sounds
/// "substituindo" the host Windows sounds): which HKCU AppEvents
/// event each extracted era sound takes over when the era is applied,
/// as (app, event, pack sound name). Only sounds the era's medium
/// actually carries are mapped -- an event with no era sound keeps
/// the host's, never an invented file. 3.1 carries only
/// asterisk/exclamation/error; 95 adds startup; 98/2000 logon,
/// recycle and navigation; XP the full set of its Media folder;
/// Vista/7 theirs (no question sound file in either medium, so
/// SystemQuestion keeps the host's there). The host applies these
/// reversibly (backup + restore) in `era_sounds`.
pub fn host_sound_events(era: PackEra) -> &'static [(&'static str, &'static str, &'static str)] {
    const BASE: &[(&str, &str, &str)] = &[
        (".Default", "SystemAsterisk", "sounds/asterisk"),
        (".Default", "SystemExclamation", "sounds/exclamation"),
        (".Default", "SystemHand", "sounds/error"),
    ];
    const CLASSIC: &[(&str, &str, &str)] = &[
        (".Default", "SystemAsterisk", "sounds/asterisk"),
        (".Default", "SystemExclamation", "sounds/exclamation"),
        (".Default", "SystemHand", "sounds/error"),
        (".Default", "WindowsLogon", "sounds/startup"),
    ];
    // 98's medium carries no logoff file; that event keeps the host's.
    const WIN98: &[(&str, &str, &str)] = &[
        (".Default", "SystemAsterisk", "sounds/asterisk"),
        (".Default", "SystemExclamation", "sounds/exclamation"),
        (".Default", "SystemHand", "sounds/error"),
        (".Default", "WindowsLogon", "sounds/logon"),
        ("Explorer", "EmptyRecycleBin", "sounds/empty-recycle-bin"),
        ("Explorer", "Navigating", "sounds/navigate"),
    ];
    const WIN2000: &[(&str, &str, &str)] = &[
        (".Default", "SystemAsterisk", "sounds/asterisk"),
        (".Default", "SystemExclamation", "sounds/exclamation"),
        (".Default", "SystemHand", "sounds/error"),
        (".Default", "WindowsLogon", "sounds/logon"),
        (".Default", "WindowsLogoff", "sounds/logoff"),
        ("Explorer", "EmptyRecycleBin", "sounds/empty-recycle-bin"),
        ("Explorer", "Navigating", "sounds/navigate"),
    ];
    const FULL: &[(&str, &str, &str)] = &[
        (".Default", "SystemAsterisk", "sounds/asterisk"),
        (".Default", "SystemExclamation", "sounds/exclamation"),
        (".Default", "SystemHand", "sounds/critical-stop"),
        (".Default", "SystemDefault", "sounds/default"),
        (".Default", "SystemNotification", "sounds/balloon"),
        (".Default", "WindowsLogon", "sounds/logon"),
        (".Default", "WindowsLogoff", "sounds/logoff"),
        (".Default", "DeviceConnect", "sounds/hardware-insert"),
        (".Default", "DeviceDisconnect", "sounds/hardware-remove"),
        (".Default", "DeviceFail", "sounds/hardware-fail"),
        (".Default", "LowBatteryAlarm", "sounds/battery-low"),
        (".Default", "CriticalBatteryAlarm", "sounds/battery-critical"),
        ("Explorer", "EmptyRecycleBin", "sounds/empty-recycle-bin"),
        ("Explorer", "Navigating", "sounds/navigate"),
        (".Default", "MenuCommand", "sounds/menu-command"),
        (".Default", "Minimize", "sounds/minimize"),
        (".Default", "RestoreDown", "sounds/restore"),
        (".Default", "RestoreUp", "sounds/restore"),
        (".Default", "PrintComplete", "sounds/print-complete"),
        (".Default", "BlockedPopup", "sounds/blocked-popup"),
        (".Default", "WindowsUAC", "sounds/user-account-control"),
    ];
    match era {
        PackEra::Win31 => BASE,
        PackEra::Win95 => CLASSIC,
        PackEra::Win98 => WIN98,
        PackEra::Win2000 => WIN2000,
        PackEra::Xp | PackEra::Vista | PackEra::Seven => FULL,
    }
}

/// Every name the extractor looks for in an era's medium, mirroring
/// `tools/dev/extract-era-assets.py` (measured on the owner's 3.1/95/98 SE/XP
/// SP3 ISOs, and on the Vista SP2/Windows 7 SP1 ISOs' install.wim metadata
/// in lot 5, all 2026-12-16; lot 10 adds the era icons
/// measured 2026-12-17; Vista/7 icons follow the same rule, verified
/// against the WIM's SHA-1 or not extracted). Win2000 has no medium in the
/// owner's set, so no catalog: its look uses the neutral fallback, or a pack
/// the person assembled by hand under these same well-known names.
pub fn expected_names(era: PackEra) -> &'static [&'static str] {
    match era {
        PackEra::Win31 => &[
        "sounds/asterisk", "sounds/error", "sounds/exclamation", "wallpaper/256color",
        "wallpaper/argyle", "wallpaper/castle", "wallpaper/default", "wallpaper/egypt",
        "wallpaper/honey", "wallpaper/redbrick", "wallpaper/rivets", "wallpaper/squares",
        "wallpaper/thatch", "wallpaper/zigzag",
        ],
        PackEra::Win95 => &[
        "alt-tab/icon-default", "cursors/alternate", "cursors/busy", "cursors/diagonal-nesw",
        "cursors/diagonal-nwse", "cursors/handwriting", "cursors/help", "cursors/horizontal",
        "cursors/move", "cursors/normal", "cursors/precision", "cursors/text",
        "cursors/unavailable", "cursors/vertical", "cursors/working", "icons/control-panel",
        "icons/drive", "icons/folder", "icons/my-computer", "icons/network",
        "icons/printers", "icons/recycle-bin-empty", "icons/recycle-bin-full", "sounds/asterisk",
        "sounds/blip", "sounds/error", "sounds/exclamation", "sounds/ring-in",
        "sounds/startup", "wallpaper/3d-blocks", "wallpaper/bamboo", "wallpaper/bubbles",
        "wallpaper/circles", "wallpaper/default", "wallpaper/egypt", "wallpaper/forest",
        "wallpaper/gator", "wallpaper/halftone", "wallpaper/hounds-tooth", "wallpaper/mesh",
        "wallpaper/pinstripe", "wallpaper/pyramid", "wallpaper/red-tile", "wallpaper/rivets",
        "wallpaper/sand", "wallpaper/thatch", "wallpaper/weave",
        ],
        PackEra::Win98 => &[
        "alt-tab/icon-default", "cursors/alternate", "cursors/busy", "cursors/diagonal-nesw",
        "cursors/diagonal-nwse", "cursors/handwriting", "cursors/help", "cursors/horizontal",
        "cursors/link", "cursors/move", "cursors/normal", "cursors/precision",
        "cursors/text", "cursors/unavailable", "cursors/vertical", "cursors/working",
        "icons/applet-accessibility", "icons/applet-add-hardware", "icons/applet-date-time", "icons/applet-display",
        "icons/applet-fonts", "icons/applet-game-controllers", "icons/applet-infrared", "icons/applet-internet-options",
        "icons/applet-keyboard", "icons/applet-mouse", "icons/applet-multimedia", "icons/applet-network",
        "icons/applet-odbc", "icons/applet-phone-modem", "icons/applet-power", "icons/applet-printers",
        "icons/applet-programs", "icons/applet-regional", "icons/applet-scanners-cameras", "icons/applet-sounds",
        "icons/applet-system", "icons/applet-users", "icons/control-panel", "icons/drive",
        "icons/folder", "icons/my-computer", "icons/network", "icons/printers",
        "icons/recycle-bin-empty", "icons/recycle-bin-full", "icons/tray-power-ac", "icons/tray-power-charging",
        "icons/tray-volume-high", "icons/tray-volume-low", "icons/tray-volume-medium", "icons/tray-volume-muted",
        "logon/icon", "logon/welcome", "sounds/asterisk", "sounds/blip",
        "sounds/empty-recycle-bin", "sounds/error", "sounds/exclamation", "sounds/logon",
        "sounds/navigate", "sounds/ring-in", "sounds/startup", "sounds/welcome",
        "wallpaper/3d-blocks", "wallpaper/bamboo", "wallpaper/bubbles", "wallpaper/circles",
        "wallpaper/default", "wallpaper/egypt", "wallpaper/forest", "wallpaper/gator",
        "wallpaper/halftone", "wallpaper/hounds-tooth", "wallpaper/mesh", "wallpaper/pinstripe",
        "wallpaper/pyramid", "wallpaper/red-tile", "wallpaper/rivets", "wallpaper/sand",
        "wallpaper/thatch", "wallpaper/weave",
        ],
        PackEra::Win2000 => &[
        "alt-tab/icon-default", "cursors/busy", "cursors/help", "cursors/link",
        "cursors/normal", "cursors/working", "icons/control-panel", "icons/drive",
        "icons/folder", "icons/my-computer", "icons/network", "icons/printers",
        "icons/recycle-bin-empty", "icons/recycle-bin-full", "sounds/asterisk",
        "sounds/blip", "sounds/empty-recycle-bin", "sounds/error", "sounds/exclamation",
        "sounds/logoff", "sounds/logon", "sounds/navigate", "sounds/ring-in",
        "sounds/ring-out", "wallpaper/bigfoot", "wallpaper/blue-lace-16",
        "wallpaper/bubbles", "wallpaper/coffee-bean", "wallpaper/default",
        "wallpaper/feather-texture", "wallpaper/gone-fishing", "wallpaper/greenstone",
        "wallpaper/prairie-wind", "wallpaper/rhododendron", "wallpaper/river-sumida",
        "wallpaper/santa-fe-stucco", "wallpaper/soap-bubbles", "wallpaper/zapotec",
        "wallpaper/winnt",
        ],
        PackEra::Xp => &[
        "alt-tab/icon-default", "cursors/alternate", "cursors/busy", "cursors/diagonal-nesw",
        "cursors/diagonal-nwse", "cursors/handwriting", "cursors/help", "cursors/horizontal",
        "cursors/link", "cursors/move", "cursors/normal", "cursors/precision",
        "cursors/text", "cursors/unavailable", "cursors/vertical", "cursors/working",
        "icons/applet-accessibility", "icons/applet-add-hardware", "icons/applet-admin-tools", "icons/applet-date-time",
        "icons/applet-display", "icons/applet-firewall", "icons/applet-fonts", "icons/applet-game-controllers",
        "icons/applet-infrared", "icons/applet-internet-options", "icons/applet-keyboard", "icons/applet-mouse",
        "icons/applet-network", "icons/applet-odbc", "icons/applet-phone-modem", "icons/applet-power",
        "icons/applet-printers", "icons/applet-programs", "icons/applet-regional", "icons/applet-scanners-cameras",
        "icons/applet-security-center", "icons/applet-sounds", "icons/applet-speech", "icons/applet-system",
        "icons/applet-users", "icons/applet-windows-update", "icons/category-accessibility", "icons/category-appearance",
        "icons/category-date-time-language", "icons/category-network-internet", "icons/category-performance", "icons/category-printers-hardware",
        "icons/category-programs", "icons/category-security", "icons/category-sounds-speech", "icons/category-user-accounts",
        "icons/control-panel", "icons/drive", "icons/folder", "icons/my-computer",
        "icons/network", "icons/printers", "icons/recycle-bin-empty", "icons/recycle-bin-full",
        "icons/tray-network-both", "icons/tray-network-disconnected", "icons/tray-network-idle", "icons/tray-network-receive",
        "icons/tray-network-send", "icons/tray-power-charging", "icons/tray-volume-high", "icons/tray-volume-low",
        "icons/tray-volume-medium", "icons/tray-volume-muted", "logon/default-picture", "logon/divider-bottom",
        "logon/divider-top", "logon/divider-vertical", "logon/glow", "logon/go-button",
        "logon/info-button", "logon/lock", "logon/logo", "logon/logo-alt",
        "logon/logoff", "logon/picture-frame", "logon/picture-frame-hot", "logon/power-button",
        "logon/uifile", "logon/undock-button", "logon/user-picture-airplane", "logon/user-picture-astronaut",
        "logon/user-picture-beach", "logon/user-picture-butterfly", "logon/user-picture-car", "logon/user-picture-cat",
        "logon/user-picture-chess", "logon/user-picture-dirt-bike", "logon/user-picture-dog", "logon/user-picture-drip",
        "logon/user-picture-duck", "logon/user-picture-fish", "logon/user-picture-frog", "logon/user-picture-guest",
        "logon/user-picture-guitar", "logon/user-picture-horses", "logon/user-picture-kick", "logon/user-picture-lift-off",
        "logon/user-picture-palm-tree", "logon/user-picture-pink-flower", "logon/user-picture-red-flower", "logon/user-picture-skater",
        "logon/user-picture-snowflake", "logon/user-picture-soccer", "logon/welcome", "sounds/asterisk",
        "sounds/balloon", "sounds/battery-critical", "sounds/battery-low", "sounds/blocked-popup",
        "sounds/critical-stop", "sounds/default", "sounds/empty-recycle-bin", "sounds/error",
        "sounds/exclamation", "sounds/hardware-fail", "sounds/hardware-insert", "sounds/hardware-remove",
        "sounds/information-bar", "sounds/logoff", "sounds/logon", "sounds/menu-command",
        "sounds/minimize", "sounds/navigate", "sounds/notify", "sounds/print-complete",
        "sounds/restore", "sounds/ring-in", "sounds/ring-out", "sounds/shutdown",
        "sounds/startup", "wallpaper/ascent", "wallpaper/autumn", "wallpaper/azul",
        "wallpaper/crystal", "wallpaper/default", "wallpaper/follow", "wallpaper/friend",
        "wallpaper/home", "wallpaper/moon-flower", "wallpaper/paris", "wallpaper/peace",
        "wallpaper/power", "wallpaper/purple-flower", "wallpaper/radiance", "wallpaper/red-moon-desert",
        "wallpaper/ripple", "wallpaper/stonehenge", "wallpaper/sunset", "wallpaper/tulips",
        "wallpaper/verona", "wallpaper/vortec-space", "wallpaper/water-lilies", "wallpaper/wind",
        "wallpaper/windows-xp", "wallpaper/winter",
        ],
        PackEra::Vista => &[
        "cursors/alternate", "cursors/busy", "cursors/diagonal-nesw", "cursors/diagonal-nwse",
        "cursors/handwriting", "cursors/help", "cursors/horizontal", "cursors/link",
        "cursors/move", "cursors/normal", "cursors/unavailable", "cursors/vertical",
        "cursors/working", "icons/applet-accessibility", "icons/applet-add-hardware", "icons/applet-admin-tools",
        "icons/applet-autoplay", "icons/applet-backup", "icons/applet-bitlocker", "icons/applet-color-management",
        "icons/applet-date-time", "icons/applet-default-programs", "icons/applet-device-manager", "icons/applet-display",
        "icons/applet-firewall", "icons/applet-folder-options", "icons/applet-fonts", "icons/applet-gadgets",
        "icons/applet-game-controllers", "icons/applet-indexing", "icons/applet-infrared", "icons/applet-internet-options",
        "icons/applet-keyboard", "icons/applet-mobility", "icons/applet-mouse", "icons/applet-network",
        "icons/applet-odbc", "icons/applet-offline-files", "icons/applet-parental-controls", "icons/applet-pen-touch",
        "icons/applet-performance-info", "icons/applet-phone-modem", "icons/applet-power", "icons/applet-printers",
        "icons/applet-programs", "icons/applet-regional", "icons/applet-scheduled-tasks", "icons/applet-security-center",
        "icons/applet-sounds", "icons/applet-speech", "icons/applet-sync-center", "icons/applet-system",
        "icons/applet-taskbar", "icons/applet-users", "icons/applet-welcome-center", "icons/applet-windows-update",
        "icons/category-accessibility", "icons/category-appearance", "icons/category-date-time-language", "icons/category-network-internet",
        "icons/category-performance", "icons/category-printers-hardware", "icons/category-programs", "icons/category-security",
        "icons/category-sounds-speech", "icons/category-user-accounts", "icons/control-panel", "icons/folder",
        "icons/game-chess-titans", "icons/game-freecell", "icons/game-hearts", "icons/game-mahjong-titans",
        "icons/game-minesweeper", "icons/game-purble-place", "icons/game-solitaire", "icons/game-spider-solitaire",
        "icons/games-explorer", "icons/my-computer", "icons/network", "icons/printers",
        "icons/recycle-bin-empty", "icons/recycle-bin-full", "icons/tray-network-disconnected", "icons/tray-network-limited",
        "icons/tray-network-wifi-0", "icons/tray-network-wifi-1", "icons/tray-network-wifi-2", "icons/tray-network-wifi-3",
        "icons/tray-network-wifi-4", "icons/tray-network-wifi-5", "icons/tray-network-wired", "icons/tray-power-0",
        "icons/tray-power-1", "icons/tray-power-2", "icons/tray-power-3", "icons/tray-power-4",
        "icons/tray-power-5", "icons/tray-power-6", "icons/tray-power-7", "icons/tray-power-8",
        "icons/tray-power-ac", "icons/tray-power-charging", "icons/tray-volume-high", "icons/tray-volume-low",
        "icons/tray-volume-medium", "icons/tray-volume-muted", "logon/background", "logon/branding",
        "logon/default-picture", "logon/guest-picture", "logon/lock", "logon/logoff",
        "logon/picture-frame", "logon/picture-frame-large", "logon/uifile", "logon/user-picture-tile-10",
        "logon/user-picture-tile-11", "logon/user-picture-tile-12", "logon/user-picture-tile-2", "logon/user-picture-tile-3",
        "logon/user-picture-tile-4", "logon/user-picture-tile-5", "logon/user-picture-tile-6", "logon/user-picture-tile-7",
        "logon/user-picture-tile-8", "logon/user-picture-tile-9", "logon/welcome", "sounds/asterisk",
        "sounds/balloon", "sounds/battery-critical", "sounds/battery-low", "sounds/blocked-popup",
        "sounds/critical-stop", "sounds/default", "sounds/empty-recycle-bin", "sounds/error",
        "sounds/exclamation", "sounds/hardware-fail", "sounds/hardware-insert", "sounds/hardware-remove",
        "sounds/information-bar", "sounds/logoff", "sounds/logon", "sounds/menu-command",
        "sounds/minimize", "sounds/navigate", "sounds/notify", "sounds/print-complete",
        "sounds/restore", "sounds/ring-in", "sounds/ring-out", "sounds/shutdown",
        "sounds/startup", "sounds/user-account-control", "wallpaper/default",
        "themes/aero", "themes/classic", "wallpaper/img1", "wallpaper/img2",
        "wallpaper/img3", "wallpaper/img4", "wallpaper/img5", "wallpaper/img6",
        "wallpaper/img7", "wallpaper/img8", "wallpaper/img9", "wallpaper/img10",
        "wallpaper/img11", "wallpaper/img12", "wallpaper/img13", "wallpaper/img14",
        "wallpaper/img15", "wallpaper/img16", "wallpaper/img17", "wallpaper/img18",
        "wallpaper/img19", "wallpaper/img20", "wallpaper/img21", "wallpaper/img22",
        "wallpaper/img23", "wallpaper/img24", "wallpaper/img25", "wallpaper/img26",
        "wallpaper/img27", "wallpaper/img28", "wallpaper/img29", "wallpaper/img30",
        "wallpaper/img31", "wallpaper/img32", "wallpaper/img33", "wallpaper/img34",
        "wallpaper/img35", "wallpaper/img36",
        ],
        PackEra::Seven => &[
        "cursors/alternate", "cursors/busy", "cursors/diagonal-nesw", "cursors/diagonal-nwse",
        "cursors/handwriting", "cursors/help", "cursors/horizontal", "cursors/link",
        "cursors/move", "cursors/normal", "cursors/unavailable", "cursors/vertical",
        "cursors/working", "icons/applet-accessibility", "icons/applet-action-center", "icons/applet-add-hardware",
        "icons/applet-admin-tools", "icons/applet-autoplay", "icons/applet-backup", "icons/applet-biometric",
        "icons/applet-bitlocker", "icons/applet-color-management", "icons/applet-credential-manager", "icons/applet-date-time",
        "icons/applet-default-programs", "icons/applet-device-manager", "icons/applet-display", "icons/applet-firewall",
        "icons/applet-folder-options", "icons/applet-fonts", "icons/applet-gadgets", "icons/applet-game-controllers",
        "icons/applet-getting-started", "icons/applet-homegroup", "icons/applet-indexing", "icons/applet-infrared",
        "icons/applet-internet-options", "icons/applet-keyboard", "icons/applet-location-sensors", "icons/applet-mobility",
        "icons/applet-mouse", "icons/applet-network", "icons/applet-notification-icons", "icons/applet-odbc",
        "icons/applet-offline-files", "icons/applet-parental-controls", "icons/applet-pen-touch", "icons/applet-performance-info",
        "icons/applet-phone-modem", "icons/applet-power", "icons/applet-printers", "icons/applet-programs",
        "icons/applet-recovery", "icons/applet-regional", "icons/applet-remoteapp", "icons/applet-scheduled-tasks",
        "icons/applet-security-center", "icons/applet-sounds", "icons/applet-speech", "icons/applet-sync-center",
        "icons/applet-system", "icons/applet-taskbar", "icons/applet-troubleshooting", "icons/applet-users",
        "icons/applet-windows-update", "icons/category-accessibility", "icons/category-appearance", "icons/category-date-time-language",
        "icons/category-network-internet", "icons/category-performance", "icons/category-printers-hardware", "icons/category-programs",
        "icons/category-security", "icons/category-sounds-speech", "icons/category-user-accounts", "icons/control-panel",
        "icons/folder", "icons/game-chess-titans", "icons/game-freecell", "icons/game-hearts",
        "icons/game-mahjong-titans", "icons/game-minesweeper", "icons/game-purble-place", "icons/game-solitaire",
        "icons/game-spider-solitaire", "icons/games-explorer", "icons/my-computer", "icons/network",
        "icons/printers", "icons/recycle-bin-empty", "icons/recycle-bin-full", "icons/tray-action-center",
        "icons/tray-action-center-error", "icons/tray-action-center-warning", "icons/tray-network-disconnected", "icons/tray-network-limited",
        "icons/tray-network-wifi-0", "icons/tray-network-wifi-1", "icons/tray-network-wifi-2", "icons/tray-network-wifi-3",
        "icons/tray-network-wifi-4", "icons/tray-network-wifi-5", "icons/tray-network-wifi-limited-0", "icons/tray-network-wifi-limited-1",
        "icons/tray-network-wifi-limited-2", "icons/tray-network-wifi-limited-3", "icons/tray-network-wifi-limited-4", "icons/tray-network-wifi-limited-5",
        "icons/tray-network-wired", "icons/tray-power-0", "icons/tray-power-1", "icons/tray-power-2",
        "icons/tray-power-3", "icons/tray-power-4", "icons/tray-power-5", "icons/tray-power-6",
        "icons/tray-power-7", "icons/tray-power-8", "icons/tray-power-ac", "icons/tray-power-charging",
        "icons/tray-volume-high", "icons/tray-volume-low", "icons/tray-volume-medium", "icons/tray-volume-muted",
        "logon/background", "logon/branding", "logon/default-picture", "logon/guest-picture",
        "logon/lock", "logon/logoff", "logon/picture-frame", "logon/picture-frame-large",
        "logon/uifile", "logon/user-picture-tile-10", "logon/user-picture-tile-11", "logon/user-picture-tile-12",
        "logon/user-picture-tile-13", "logon/user-picture-tile-14", "logon/user-picture-tile-15", "logon/user-picture-tile-16",
        "logon/user-picture-tile-17", "logon/user-picture-tile-18", "logon/user-picture-tile-19", "logon/user-picture-tile-20",
        "logon/user-picture-tile-21", "logon/user-picture-tile-22", "logon/user-picture-tile-23", "logon/user-picture-tile-24",
        "logon/user-picture-tile-25", "logon/user-picture-tile-26", "logon/user-picture-tile-27", "logon/user-picture-tile-28",
        "logon/user-picture-tile-29", "logon/user-picture-tile-30", "logon/user-picture-tile-31", "logon/user-picture-tile-32",
        "logon/user-picture-tile-33", "logon/user-picture-tile-34", "logon/user-picture-tile-35", "logon/user-picture-tile-36",
        "logon/user-picture-tile-37", "logon/user-picture-tile-38", "logon/user-picture-tile-39", "logon/user-picture-tile-40",
        "logon/user-picture-tile-41", "logon/user-picture-tile-42", "logon/user-picture-tile-43", "logon/user-picture-tile-44",
        "logon/welcome", "sounds/asterisk", "sounds/balloon", "sounds/battery-critical",
        "sounds/battery-low", "sounds/blocked-popup", "sounds/critical-stop", "sounds/default",
        "sounds/empty-recycle-bin", "sounds/error", "sounds/exclamation", "sounds/hardware-fail",
        "sounds/hardware-insert", "sounds/hardware-remove", "sounds/information-bar", "sounds/logoff",
        "sounds/logon", "sounds/menu-command", "sounds/minimize", "sounds/navigate",
        "sounds/notify", "sounds/print-complete", "sounds/restore", "sounds/ring-in",
        "sounds/ring-out", "sounds/shutdown", "sounds/startup", "sounds/user-account-control",
        "wallpaper/default",
        "themes/aero", "themes/architecture", "themes/characters", "themes/landscapes",
        "themes/nature", "themes/scenes", "themes/ease-basic", "themes/ease-classic",
        "themes/ease-hc1", "themes/ease-hc2", "themes/ease-hcblack", "themes/ease-hcwhite",
        "wallpaper/nature-img1", "wallpaper/nature-img2", "wallpaper/nature-img3", "wallpaper/nature-img4",
        "wallpaper/nature-img5", "wallpaper/nature-img6", "wallpaper/landscapes-img7", "wallpaper/landscapes-img8",
        "wallpaper/landscapes-img9", "wallpaper/landscapes-img10", "wallpaper/landscapes-img11", "wallpaper/landscapes-img12",
        "wallpaper/architecture-img13", "wallpaper/architecture-img14", "wallpaper/architecture-img15", "wallpaper/architecture-img16",
        "wallpaper/architecture-img17", "wallpaper/architecture-img18", "wallpaper/characters-img19", "wallpaper/characters-img20",
        "wallpaper/characters-img21", "wallpaper/characters-img22", "wallpaper/characters-img23", "wallpaper/characters-img24",
        "wallpaper/scenes-img25", "wallpaper/scenes-img26", "wallpaper/scenes-img27", "wallpaper/scenes-img28",
        "wallpaper/scenes-img29", "wallpaper/scenes-img30",
        ],
    }
}

// --- Decoding the pack's pictures in memory --------------------------------------
// The files stay byte for byte as extracted; decoding happens here, in memory,
// at runtime only. BMP wallpapers (95/98/3.1) and ICO/CUR icons and cursors are
// decoded by this code, so no platform picture reader has to know them; JPEG
// (XP/Vista/7 wallpapers) is `crate::jpeg`'s, PNG-compressed icon entries are
// left to the platform reader.

use crate::display::Picture;

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]))
}
fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?, *bytes.get(at + 2)?, *bytes.get(at + 3)?]))
}
fn i32_at(bytes: &[u8], at: usize) -> Option<i32> {
    u32_at(bytes, at).map(|v| v as i32)
}

/// A BMP file decoded (the classic wallpapers): uncompressed BI_RGB at 1, 4, 8,
/// 24 or 32 bits, bottom-up or top-down. Anything else is refused whole.
pub fn decode_bmp(bytes: &[u8]) -> Option<Picture> {
    if bytes.get(..2)? != b"BM" {
        return None;
    }
    let pixels_at = u32_at(bytes, 10)? as usize;
    let dib = bytes.get(14..)?;
    decode_dib(dib, pixels_at.checked_sub(14), false)
}

/// An ICO or CUR decoded at the entry nearest `want_side` (the era icons carry
/// 16/32/48; a cursor its 32): the XOR picture with its AND mask, see-through
/// where the mask says so (or where a 32-bit entry's alpha does). A
/// PNG-compressed entry is not decoded here.
pub fn decode_ico(bytes: &[u8], want_side: i32) -> Option<Picture> {
    let (_, image) = ico_entry(bytes, want_side)?;
    if image.get(..8) == Some(b"\x89PNG\r\n\x1a\n".as_slice()) {
        return None;
    }
    decode_dib(image, None, true)
}

/// A CUR file's chosen entry as the resource bits Windows creates a cursor
/// from (`CreateIconFromResourceEx`): the hotspot, then the entry's bitmap
/// bytes untouched. The platform layer makes the cursor for our own windows
/// only; no system cursor is ever touched.
pub fn cursor_resource(bytes: &[u8], want_side: i32) -> Option<(Vec<u8>, (i32, i32))> {
    if u16_at(bytes, 2)? != 2 {
        return None;
    }
    let (entry, image) = ico_entry(bytes, want_side)?;
    let (hot_x, hot_y) = (i32::from(u16_at(entry, 4)?), i32::from(u16_at(entry, 6)?));
    let mut resource = Vec::with_capacity(4 + image.len());
    resource.extend_from_slice(&(hot_x as u16).to_le_bytes());
    resource.extend_from_slice(&(hot_y as u16).to_le_bytes());
    resource.extend_from_slice(image);
    Some((resource, (hot_x, hot_y)))
}

/// The ICO/CUR entry nearest `want_side` (ties to the deeper colour), and its
/// image bytes.
fn ico_entry(bytes: &[u8], want_side: i32) -> Option<(&[u8], &[u8])> {
    if u16_at(bytes, 0)? != 0 || !matches!(u16_at(bytes, 2)?, 1 | 2) {
        return None;
    }
    let count = usize::from(u16_at(bytes, 4)?);
    if count == 0 || count > 256 {
        return None;
    }
    let mut best: Option<(i32, u16, &[u8], &[u8])> = None;
    for i in 0..count {
        let entry = bytes.get(6 + i * 16..6 + (i + 1) * 16)?;
        let side = if entry[0] == 0 { 256 } else { i32::from(entry[0]) };
        let (size, at) = (u32_at(entry, 8)? as usize, u32_at(entry, 12)? as usize);
        let image = bytes.get(at..at.checked_add(size)?)?;
        // Nearest side; an exact or larger side beats a smaller one at the
        // same distance, and deeper colour beats shallower.
        let rank = (side - want_side).abs() * 2 - i32::from(side >= want_side);
        let depth = u16_at(entry, 6).unwrap_or(0);
        if best.is_none_or(|(r, d, _, _)| rank < r || (rank == r && depth > d)) {
            best = Some((rank, depth, entry, image));
        }
    }
    best.map(|(_, _, entry, image)| (entry, image))
}

/// A device-independent bitmap: the BITMAPINFOHEADER and what follows it.
/// `icon` is the ICO/CUR form (the header's height counts XOR and AND rows
/// together, and the AND mask follows the XOR picture).
fn decode_dib(dib: &[u8], pixels_at: Option<usize>, icon: bool) -> Option<Picture> {
    let header = u32_at(dib, 0)? as usize;
    if header < 40 {
        return None;
    }
    let (w, height_raw) = (i32_at(dib, 4)?, i32_at(dib, 8)?);
    let (planes, bpp, compression) = (u16_at(dib, 12)?, u16_at(dib, 14)?, u32_at(dib, 16)?);
    if planes != 1 || compression != 0 || !matches!(bpp, 1 | 4 | 8 | 24 | 32) {
        return None;
    }
    let h = if icon { height_raw.unsigned_abs() as i32 / 2 } else { height_raw.unsigned_abs() as i32 };
    if w <= 0 || h <= 0 || !crate::display::size_taken(i64::from(w), i64::from(h)) {
        return None;
    }
    let top_down = height_raw < 0 && !icon;
    let palette: Vec<u32> = if bpp <= 8 {
        let used = u32_at(dib, 32).unwrap_or(0);
        let count = if used == 0 { 1usize << bpp } else { used as usize };
        if count > 256 {
            return None;
        }
        (0..count)
            .map(|i| {
                let at = header + i * 4;
                let (b, g, r) = (*dib.get(at)?, *dib.get(at + 1)?, *dib.get(at + 2)?);
                Some(0xFF00_0000 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))
            })
            .collect::<Option<Vec<u32>>>()?
    } else {
        Vec::new()
    };
    let pixels_at = pixels_at.unwrap_or(header + palette.len() * 4);
    let stride = ((w as usize * usize::from(bpp) + 31) / 32) * 4;
    let xor = dib.get(pixels_at..pixels_at.checked_add(stride.checked_mul(h as usize)?)?)?;
    let mask = if icon {
        let mask_stride = ((w as usize + 31) / 32) * 4;
        let at = pixels_at + stride * h as usize;
        dib.get(at..at + mask_stride * h as usize)
    } else {
        None
    };
    // A 32-bit picture whose alpha is all zero carries no alpha (the classic
    // icons): the AND mask, or opacity, decides then.
    let has_alpha = bpp == 32 && xor.chunks_exact(4).any(|px| px[3] != 0);
    let mut pixels = vec![0u32; (w * h) as usize];
    for y in 0..h {
        let src_y = if top_down { y } else { h - 1 - y } as usize;
        let row = &xor[src_y * stride..(src_y + 1) * stride];
        for x in 0..w {
            let x = x as usize;
            let see_through = mask.is_some_and(|m| {
                let mask_stride = ((w as usize + 31) / 32) * 4;
                m[src_y * mask_stride + x / 8] >> (7 - x % 8) & 1 == 1
            });
            let pixel = match bpp {
                1 => *palette.get(usize::from(row[x / 8] >> (7 - x % 8) & 1))?,
                4 => {
                    let byte = row[x / 2];
                    *palette.get(usize::from(if x % 2 == 0 { byte >> 4 } else { byte & 0xF }))?
                }
                8 => *palette.get(usize::from(row[x]))?,
                24 => {
                    let at = x * 3;
                    0xFF00_0000 | u32::from(row[at + 2]) << 16 | u32::from(row[at + 1]) << 8 | u32::from(row[at])
                }
                _ => {
                    let at = x * 4;
                    let (b, g, r, a) = (row[at], row[at + 1], row[at + 2], row[at + 3]);
                    if has_alpha {
                        if a == 0 {
                            0
                        } else {
                            u32::from(a) << 24 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
                        }
                    } else {
                        0xFF00_0000 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
                    }
                }
            };
            pixels[y as usize * w as usize + x] = if see_through && !(bpp == 32 && has_alpha) { 0 } else { pixel };
        }
    }
    Some(Picture { width: w, height: h, pixels })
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
    /// The catalogs mirror the extractor's lists (measured on the owner's media,
    /// 2026-12-16): every name is a valid asset name, none repeats, and the
    /// counts are the extractor's own.
    #[test]
    fn expected_names_mirror_the_extractor() {
        for (era, count) in [
            (PackEra::Win31, 14),
            (PackEra::Win95, 47),
            (PackEra::Win98, 82),
            (PackEra::Win2000, 39),
            (PackEra::Xp, 162),
            (PackEra::Vista, 193),
            (PackEra::Seven, 239),
        ] {
            let names = expected_names(era);
            assert_eq!(names.len(), count, "{}", era.dir());
            let mut sorted = names.to_vec();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), names.len(), "{}: no name twice", era.dir());
            assert!(names.iter().all(|n| valid_name(n)), "{}", era.dir());
        }
        // Every era, 3.1 to 7 without exception, carries its classic
        // default wallpaper in the pack (Athrio, 2026-12-21).
        for era in PackEra::ALL {
            assert!(expected_names(era).contains(&WALLPAPER_DEFAULT), "{}", era.dir());
        }
        // The sounds and cursors the wiring asks for exist where the era
        // shipped them, and only there.
        assert!(expected_names(PackEra::Xp).contains(&SOUND_MENU_COMMAND));
        assert!(expected_names(PackEra::Win98).contains(&SOUND_EMPTY_RECYCLE_BIN));
        assert!(!expected_names(PackEra::Win95).contains(&SOUND_EMPTY_RECYCLE_BIN));
        assert!(expected_names(PackEra::Xp).contains(&CURSOR_LINK));
        assert!(expected_names(PackEra::Win98).contains(&CURSOR_LINK));
        assert!(!expected_names(PackEra::Win95).contains(&CURSOR_LINK));
        assert!(expected_names(PackEra::Win98).contains(&ALT_TAB_ICON));
        // Lot 11: every logon resource the media carries is expected
        // where it exists (XP/Vista/7 full furniture, 98 sound + icon).
        for era in [PackEra::Xp, PackEra::Vista, PackEra::Seven] {
            for name in ["logon/uifile", "logon/picture-frame", "logon/default-picture", "logon/welcome"] {
                assert!(expected_names(era).contains(&name), "{} {name}", era.dir());
            }
        }
        assert!(expected_names(PackEra::Vista).contains(&"logon/background"));
        assert!(expected_names(PackEra::Seven).contains(&"logon/branding"));
        assert!(expected_names(PackEra::Win98).contains(&"logon/icon"));
    }

    fn dib(w: i32, h: i32, bpp: u16, palette: &[(u8, u8, u8)], xor: &[u8], mask: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&w.to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&bpp.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0i32.to_le_bytes());
        out.extend_from_slice(&0i32.to_le_bytes());
        out.extend_from_slice(&(palette.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        for &(r, g, b) in palette {
            out.extend_from_slice(&[b, g, r, 0]);
        }
        out.extend_from_slice(xor);
        out.extend_from_slice(mask);
        out
    }

    /// A classic BMP wallpaper decodes in memory: palette colours, bottom-up
    /// rows, opaque pixels.
    #[test]
    fn a_bmp_wallpaper_decodes() {
        // 2x2, 8 bits: top row red/green, bottom blue/white (stored bottom-up).
        let palette = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 255)];
        let image = dib(2, 2, 8, &palette, &[2, 3, 0, 0, 0, 1, 0, 0], &[]);
        let mut bmp = Vec::new();
        bmp.extend_from_slice(b"BM");
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&((14 + image.len() - 8) as u32).to_le_bytes());
        bmp.extend_from_slice(&image);
        let picture = decode_bmp(&bmp).expect("a plain BMP");
        assert_eq!((picture.width, picture.height), (2, 2));
        assert_eq!(picture.pixels, [0xFFFF_0000, 0xFF00_FF00, 0xFF00_00FF, 0xFFFF_FFFF]);
        assert!(decode_bmp(b"not a bmp").is_none());
        assert!(decode_bmp(&bmp[..20]).is_none(), "truncated is refused whole");
    }

    /// An ICO/CUR decodes with its AND mask see-through, and a CUR's resource
    /// bits carry its hotspot before the bitmap untouched.
    #[test]
    fn an_icon_and_cursor_decode_with_their_mask() {
        // 2x2, 4 bits, header height doubled (XOR+AND). Top-left see-through.
        let mut palette = vec![(0, 0, 0); 16];
        palette[1] = (255, 0, 0);
        palette[2] = (0, 255, 0);
        palette[3] = (0, 0, 255);
        palette[4] = (255, 255, 255);
        let image = dib(2, 4, 4, &palette, &[0x34, 0, 0, 0, 0x12, 0, 0, 0], &[0, 0, 0, 0, 0x80, 0, 0, 0]);
        let ico = |kind: u16, hot: (u16, u16)| {
            let mut out = Vec::new();
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&kind.to_le_bytes());
            out.extend_from_slice(&1u16.to_le_bytes());
            out.extend_from_slice(&[2, 2, 16, 0]);
            out.extend_from_slice(&hot.0.to_le_bytes());
            out.extend_from_slice(&hot.1.to_le_bytes());
            out.extend_from_slice(&(image.len() as u32).to_le_bytes());
            out.extend_from_slice(&22u32.to_le_bytes());
            out.extend_from_slice(&image);
            out
        };
        let picture = decode_ico(&ico(1, (1, 4)), 32).expect("a plain ICO");
        assert_eq!(picture.pixels, [0, 0xFF00_FF00, 0xFF00_00FF, 0xFFFF_FFFF]);
        let (resource, hot) = cursor_resource(&ico(2, (1, 0)), 32).expect("a plain CUR");
        assert_eq!(hot, (1, 0));
        assert_eq!(&resource[..4], &[1, 0, 0, 0], "the hotspot leads the resource bits");
        assert_eq!(&resource[4..], &image[..], "the bitmap bytes untouched");
        assert!(cursor_resource(&ico(1, (0, 0)), 32).is_none(), "an ICO is not a cursor");
    }


    #[test]
    fn host_sound_events_only_name_sounds_the_medium_carries() {
        for era in PackEra::ALL {
            let expected = expected_names(era);
            for (app, event, sound) in host_sound_events(era) {
                assert!(!app.is_empty() && !event.is_empty());
                // XP has no user-account-control file (pre-Vista):
                // that event keeps the host sound there,
                // filtered by the host against the mounted pack.
                if era == PackEra::Xp
                    && *sound == "sounds/user-account-control"
                {
                    continue;
                }
                assert!(
                    expected.contains(sound),
                    "{era:?} {event}: {sound} not in the era catalog"
                );
            }
        }
        assert_eq!(host_sound_events(PackEra::Win31).len(), 3);
        assert!(host_sound_events(PackEra::Seven).len() > 15);
    }
}
