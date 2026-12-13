//! The XP and 7 styles' own pictures where the classic looks show a classic one (2026-12-03, the
//! owner's photograph: under XP the task buttons "Notepad" and "Windows Explorer" showed 2000's
//! pictures, and "the tray icons for things like wifi and sound are wrong in windows xp and windows
//! 7"). Under both styles the era is 2000's, so every picture chosen by the era alone showed 2000's;
//! this module chooses XP's or 7's instead, from the owner's own XP and 7 (`art/src/xp.rs`,
//! `art/src/seven.rs`; `private/probes/tray-pictures`).
//!
//! - The classic-picture table (`window_icons`: Notepad, folder windows, My Documents, My Computer,
//!   the Recycle Bin, Control Panel): XP's own pictures of the same things (a folder window shows
//!   XP's open folder, as its caption does on the owner's XP); a button holding several of
//!   Explorer's windows shows Windows Explorer's picture (XP groups by program and names the button
//!   "Windows Explorer"). Under 7 a slot is a program's: Explorer's windows show Windows Explorer's
//!   library folder (the pinned Explorer on the owner's 7), Notepad 7's Notepad.
//! - The notification area: XP's speaker (stobject.dll), a cable connection's two computers
//!   (netshell.dll) or, for any other connection, XP SP2's wireless computer (xpsp2res.dll); XP's
//!   battery pictures are 2000's own, so `status::power_icon(Era::Win2000, ..)` stays. 7's speaker by
//!   level, its cable and wireless pictures (five bars: Bevel95 reads no signal strength,
//!   PROVISIONAL), its battery composed from batmeter.dll's strip (the rule is Bevel95's,
//!   PROVISIONAL).

use crate::art::{Look, Pic};
use crate::fb::Icon;
use crate::status::{Network, Power};
use crate::window_icons::ClassicWindow;
use crate::xp_icons::{self, XpIcon};

/// XP's picture of `kind`, `n` square.
pub fn xp_window(kind: ClassicWindow, n: i32) -> Icon {
    xp_icons::icon(
        match kind {
            ClassicWindow::Notepad => XpIcon::Notepad,
            ClassicWindow::Folder => XpIcon::FolderOpen,
            ClassicWindow::MyDocuments => XpIcon::MyDocuments,
            ClassicWindow::MyComputer => XpIcon::MyComputer,
            ClassicWindow::RecycleBin => XpIcon::RecycleEmpty,
            ClassicWindow::ControlPanel => XpIcon::ControlPanel,
        },
        n,
    )
}

/// XP's picture of a button holding several windows of `kind`: Windows Explorer's for Explorer's
/// folder windows. Control Panel's windows have a button of their own under every style
/// (`ClassicWindow::own_group`; XP itself put them with Explorer's, a deliberate difference), with
/// XP's Control Panel picture.
pub fn xp_group(kind: ClassicWindow, n: i32) -> Icon {
    match kind {
        ClassicWindow::Notepad | ClassicWindow::ControlPanel => xp_window(kind, n),
        _ => xp_icons::icon(XpIcon::WindowsExplorer, n),
    }
}

macro_rules! sizes {
    ($($size:literal => $key:literal),* $(,)?) => {
        &[$(($size, const { crate::art::pic($key, Look::Win7) })),*]
    };
}

type Sizes = &'static [(i32, Pic)];

const SEVEN_NOTEPAD: Sizes = sizes![16 => "seven/icon-notepad-16", 24 => "seven/icon-notepad-24", 32 => "seven/icon-notepad-32", 48 => "seven/icon-notepad-48"];
const SEVEN_EXPLORER: Sizes =
    sizes![16 => "seven/icon-explorer-16", 24 => "seven/icon-explorer-24", 32 => "seven/icon-explorer-32", 48 => "seven/icon-explorer-48"];
const SEVEN_MEDIA_PLAYER: Sizes = sizes![16 => "seven/icon-media-player-16", 24 => "seven/icon-media-player-24", 32 => "seven/icon-media-player-32", 48 => "seven/icon-media-player-48"];
const SPEAKER: [Sizes; 5] = [
    sizes![16 => "seven/tray-speaker-0-16", 20 => "seven/tray-speaker-0-20", 24 => "seven/tray-speaker-0-24", 32 => "seven/tray-speaker-0-32"],
    sizes![16 => "seven/tray-speaker-1-16", 20 => "seven/tray-speaker-1-20", 24 => "seven/tray-speaker-1-24", 32 => "seven/tray-speaker-1-32"],
    sizes![16 => "seven/tray-speaker-2-16", 20 => "seven/tray-speaker-2-20", 24 => "seven/tray-speaker-2-24", 32 => "seven/tray-speaker-2-32"],
    sizes![16 => "seven/tray-speaker-3-16", 20 => "seven/tray-speaker-3-20", 24 => "seven/tray-speaker-3-24", 32 => "seven/tray-speaker-3-32"],
    sizes![16 => "seven/tray-speaker-muted-16", 20 => "seven/tray-speaker-muted-20", 24 => "seven/tray-speaker-muted-24", 32 => "seven/tray-speaker-muted-32"],
];
const WIRED: Sizes = sizes![16 => "seven/tray-net-wired-16", 20 => "seven/tray-net-wired-20", 24 => "seven/tray-net-wired-24", 32 => "seven/tray-net-wired-32"];
const WIRED_OFF: Sizes =
    sizes![16 => "seven/tray-net-wired-off-16", 20 => "seven/tray-net-wired-off-20", 24 => "seven/tray-net-wired-off-24", 32 => "seven/tray-net-wired-off-32"];
const WIRELESS: Sizes =
    sizes![16 => "seven/tray-net-wireless-16", 20 => "seven/tray-net-wireless-20", 24 => "seven/tray-net-wireless-24", 32 => "seven/tray-net-wireless-32"];
/// The wireless picture at 0 to 4 bars (5 is `WIRELESS`).
const WIRELESS_BARS: [Sizes; 5] = [
    sizes![16 => "seven/tray-net-wireless-0-16", 20 => "seven/tray-net-wireless-0-20", 24 => "seven/tray-net-wireless-0-24", 32 => "seven/tray-net-wireless-0-32"],
    sizes![16 => "seven/tray-net-wireless-1-16", 20 => "seven/tray-net-wireless-1-20", 24 => "seven/tray-net-wireless-1-24", 32 => "seven/tray-net-wireless-1-32"],
    sizes![16 => "seven/tray-net-wireless-2-16", 20 => "seven/tray-net-wireless-2-20", 24 => "seven/tray-net-wireless-2-24", 32 => "seven/tray-net-wireless-2-32"],
    sizes![16 => "seven/tray-net-wireless-3-16", 20 => "seven/tray-net-wireless-3-20", 24 => "seven/tray-net-wireless-3-24", 32 => "seven/tray-net-wireless-3-32"],
    sizes![16 => "seven/tray-net-wireless-4-16", 20 => "seven/tray-net-wireless-4-20", 24 => "seven/tray-net-wireless-4-24", 32 => "seven/tray-net-wireless-4-32"],
];
const WIRELESS_OFF: Sizes =sizes![16 => "seven/tray-net-wireless-off-16", 20 => "seven/tray-net-wireless-off-20", 24 => "seven/tray-net-wireless-off-24", 32 => "seven/tray-net-wireless-off-32"];
const BATTERY: Sizes = sizes![16 => "seven/tray-battery-16", 20 => "seven/tray-battery-20", 24 => "seven/tray-battery-24", 32 => "seven/tray-battery-32"];
/// A Jump List's entries' pictures: unpin, pin, close window (imageres.dll 5100, 5101, 5102).
const JUMP: [Sizes; 3] = [
    sizes![16 => "seven/jump-unpin-16", 20 => "seven/jump-unpin-20", 24 => "seven/jump-unpin-24", 32 => "seven/jump-unpin-32"],
    sizes![16 => "seven/jump-pin-16", 20 => "seven/jump-pin-20", 24 => "seven/jump-pin-24", 32 => "seven/jump-pin-32"],
    sizes![16 => "seven/jump-close-16", 20 => "seven/jump-close-20", 24 => "seven/jump-close-24", 32 => "seven/jump-close-32"],
];

/// A picture of `all` at `n` square: a native size as it is, else the next larger shrunk by area,
/// else the largest enlarged (Windows 7 drew a size it had, and shrank a larger one otherwise).
fn sized(all: Sizes, n: i32) -> Icon {
    let (size, pic) = all.iter().copied().find(|&(s, _)| s >= n).unwrap_or(all[all.len() - 1]);
    let native = crate::luna::icon_of(pic.bytes(), size);
    if size == n { native } else { crate::xp4::resample(&native, n, n) }
}

/// 7's picture of a slot or row of `kind`, `n` square: Notepad's, or Windows Explorer's for every one
/// of Explorer's windows (7 shows one slot per program).
pub fn seven_window(kind: ClassicWindow, n: i32) -> Icon {
    sized(if kind == ClassicWindow::Notepad { SEVEN_NOTEPAD } else { SEVEN_EXPLORER }, n)
}

/// 7's Windows Media Player picture (the Start menu's entry, brief of 2026-12-03), `n` square.
pub fn seven_media_player(n: i32) -> Icon {
    sized(SEVEN_MEDIA_PLAYER, n)
}

/// 7's picture of a Jump List's entry, `n` square: 0 "Unpin this program from taskbar", 1 "Pin this
/// program to taskbar", 2 "Close window". Windows 7 takes the next larger size to the nearest pixel
/// (168 DPI: 32 to 28, exact on two pictures).
pub fn seven_jump(which: usize, n: i32) -> Icon {
    let all = JUMP[which.min(2)];
    let (size, pic) = all.iter().copied().find(|&(s, _)| s >= n).unwrap_or(all[all.len() - 1]);
    let big = crate::luna::icon_of(pic.bytes(), size);
    let at = |i: i32| ((2 * i + 1) * size / (2 * n)) as usize;
    let pixels = (0..n).flat_map(|y| (0..n).map(move |x| (x, y))).map(|(x, y)| big.pixels[at(y) * size as usize + at(x)]).collect();
    Icon { width: n, height: n, pixels }
}

/// XP's folder of All Programs (shell32 20), 16 square: the cascade's folder rows under XP's style.
pub fn xp_programs_folder() -> Icon {
    const FOLDER: Pic = crate::art::pic("xp4/icon/folder-programs-16", Look::WinXp);
    crate::luna::icon_of(FOLDER.bytes(), 16)
}

/// XP's speaker (stobject.dll 230, muted 231).
pub fn xp_speaker(muted: bool) -> Icon {
    const NORMAL: Pic = crate::art::pic("xp4/icon/tray-speaker-16", Look::WinXp);
    const MUTED: Pic = crate::art::pic("xp4/icon/tray-speaker-muted-16", Look::WinXp);
    crate::luna::icon_of((if muted { MUTED } else { NORMAL }).bytes(), 16)
}

/// XP's network picture: the two computers of netshell.dll for a cable, XP SP2's wireless computer for
/// any other connection (the screen lit while receiving, the waves green while sending, as the two
/// computers' front and back screens: PROVISIONAL), each with its red cross when not connected.
pub fn xp_network(n: &Network) -> Icon {
    macro_rules! set {
        ($($key:literal),*) => { [$(const { crate::art::pic($key, Look::WinXp) }),*] };
    }
    const CABLE: [Pic; 5] =
        set!["xp4/icon/tray-net-idle-16", "xp4/icon/tray-net-send-16", "xp4/icon/tray-net-receive-16", "xp4/icon/tray-net-both-16", "xp4/icon/tray-net-off-16"];
    const WIFI: [Pic; 5] = set![
        "xp4/icon/tray-wifi-idle-16",
        "xp4/icon/tray-wifi-send-16",
        "xp4/icon/tray-wifi-receive-16",
        "xp4/icon/tray-wifi-both-16",
        "xp4/icon/tray-wifi-off-16"
    ];
    let set = if is_cable(n) { &CABLE } else { &WIFI };
    let i = match (n.connected, n.sending, n.receiving) {
        (false, _, _) => 4,
        (true, false, false) => 0,
        (true, true, false) => 1,
        (true, false, true) => 2,
        (true, true, true) => 3,
    };
    crate::luna::icon_of(set[i].bytes(), 16)
}

/// A cable connection (or no adapter at all, which XP and 7 showed as the cable's red cross).
fn is_cable(n: &Network) -> bool {
    n.cable || (!n.connected && n.name.is_empty())
}

/// 7's speaker by the volume (0.0 to 1.0) at `px` square: no waves at 0, then one, two or three
/// waves up to a third, two thirds and above (PROVISIONAL: the thresholds are Bevel95's), the red
/// sign when muted.
pub fn seven_speaker(volume: f32, muted: bool, px: i32) -> Icon {
    let i = if muted {
        4
    } else if volume <= 0.0 {
        0
    } else if volume <= 1.0 / 3.0 {
        1
    } else if volume <= 2.0 / 3.0 {
        2
    } else {
        3
    };
    sized(SPEAKER[i], px)
}

/// 7's network picture at `px` square: a cable's screen with its plug, the wireless bars by the
/// signal's strength (`seven_bars`; all five when it is not known), each with a red cross when not
/// connected. 7 lit nothing while data moved.
pub fn seven_network(n: &Network, px: i32) -> Icon {
    sized(
        match (is_cable(n), n.connected) {
            (true, true) => WIRED,
            (true, false) => WIRED_OFF,
            (false, true) => match seven_bars(n.signal) {
                5 => WIRELESS,
                b => WIRELESS_BARS[usize::from(b)],
            },
            (false, false) => WIRELESS_OFF,
        },
        px,
    )
}

/// What of the connection `n` the network picture of the bar style `style` shows: the bar draws it
/// again only when this changes (an outside review of 2026-12-12, finding 32: data moving was
/// compared for every style, so 7's and Vista's pictures, which show the signal's bars and never
/// the traffic, were drawn again for traffic and missed a weaker signal). The classic looks and XP
/// light their screens while data moves; XP and 7 tell a cable from Wi-Fi (no adapter: the cable's
/// red cross); 7 and Vista show the bars.
pub fn network_shown(style: crate::theme::BarStyle, n: &Network) -> (bool, bool, bool, bool, u8) {
    use crate::theme::BarStyle;
    match style {
        BarStyle::Classic | BarStyle::Win31 => (n.connected, n.sending, n.receiving, false, 0),
        BarStyle::Xp => (n.connected, n.sending, n.receiving, is_cable(n), 0),
        BarStyle::Seven | BarStyle::Vista => {
            let cable = is_cable(n);
            (n.connected, false, false, cable, if n.connected && !cable { seven_bars(n.signal) } else { 0 })
        }
    }
}

/// How many of the five bars 7's wireless picture shows for the connected network's signal quality
/// (`WLAN_ASSOCIATION_ATTRIBUTES::wlanSignalQuality`, 0 to 100: Windows' own scale, linear from -100 dBm
/// to -50 dBm), or all five when it is not known. One bar a fifth of the scale, the first from 1
/// (PROVISIONAL: Windows 7's own steps were not measured; this is the even split its five bars suggest).
pub fn seven_bars(signal: Option<u8>) -> u8 {
    match signal {
        None => 5,
        Some(q) if q >= 80 => 5,
        Some(q) if q >= 60 => 4,
        Some(q) if q >= 40 => 3,
        Some(q) if q >= 20 => 2,
        Some(q) if q >= 1 => 1,
        Some(_) => 0,
    }
}

/// Windows' signal quality (0 to 100) for a received signal strength in dBm, as
/// `WLAN_ASSOCIATION_ATTRIBUTES::wlanSignalQuality` is documented: 0 at -100 dBm or less, 100 at -50
/// dBm or more, linear between. Bevel95 reads the strength (`wlan_intf_opcode_rssi`), which carries
/// nothing of the network and is not one of the calls Windows keeps behind the location permission.
pub fn quality_of_rssi(dbm: i32) -> u8 {
    (2 * (dbm.clamp(-100, -50) + 100)) as u8
}

/// The frames of batmeter.dll's strip Bevel95 uses (see `art/src/seven.rs`).
const LEVELS: usize = 0; // 0..=8
const LOW: usize = 18;
const CRITICAL: usize = 19;
const NO_READING: usize = 30;
const MAINS_DARK: usize = 32;
const MAINS_LEVELS: usize = 33; // 33..=42

/// 7's battery picture at `px` square, composed from batmeter.dll's strip (Bevel95's rule,
/// PROVISIONAL): on mains the plug and the battery by level (ten steps); on the battery the battery by
/// level (nine steps), with the yellow warning at 10% and below and the red cross at 5% and below
/// (Windows 7's own warning levels); without a reading the empty dark battery.
pub fn seven_power(p: &Power, px: i32) -> Icon {
    let (frame, over) = match (p.on_ac, p.percent.map(|v| u32::from(v.min(100)))) {
        (Some(true), Some(v)) => (MAINS_LEVELS + ((v * 9 + 50) / 100) as usize, None),
        (Some(true), None) => (MAINS_DARK, None),
        (_, None) => (NO_READING, None),
        (_, Some(v)) => (LEVELS + ((v * 8 + 50) / 100) as usize, if v <= 5 { Some(CRITICAL) } else if v <= 10 { Some(LOW) } else { None }),
    };
    let size = BATTERY.iter().map(|&(s, _)| s).find(|&s| s >= px).unwrap_or(32);
    let pic = BATTERY.iter().find(|&&(s, _)| s == size).map_or(BATTERY[0].1, |&(_, p)| p);
    let strip = crate::luna::icon_of(pic.bytes(), size * 43);
    let mut icon = frame_of(&strip, size, frame);
    if let Some(o) = over {
        let top = frame_of(&strip, size, o);
        for (d, &s) in icon.pixels.iter_mut().zip(&top.pixels) {
            *d = over_straight(*d, s);
        }
    }
    if size == px { icon } else { crate::xp4::resample(&icon, px, px) }
}

fn frame_of(strip: &Icon, size: i32, i: usize) -> Icon {
    let x0 = i as i32 * size;
    let pixels = (0..size).flat_map(|y| (0..size).map(move |x| (x0 + x, y))).map(|(x, y)| strip.pixels[(y * strip.width + x) as usize]).collect();
    Icon { width: size, height: size, pixels }
}

/// `src` over `dst`, both straight ARGB.
fn over_straight(dst: u32, src: u32) -> u32 {
    let (sa, da) = (src >> 24, dst >> 24);
    if sa == 255 || da == 0 {
        return src;
    }
    if sa == 0 {
        return dst;
    }
    let oa = sa + da * (255 - sa) / 255;
    let ch = |shift: u32| {
        let (s, d) = ((src >> shift) & 0xFF, (dst >> shift) & 0xFF);
        ((s * sa + d * da * (255 - sa) / 255) / oa.max(1)).min(255)
    };
    oa << 24 | ch(16) << 16 | ch(8) << 8 | ch(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Era;

    fn net(connected: bool, cable: bool) -> Network {
        Network { connected, cable, name: "x".into(), ..Network::default() }
    }

    /// An outside review of 2026-12-12, finding 32: the picture is drawn again exactly when what the
    /// style's picture shows changes. Checked against the pictures themselves: two states with the
    /// same key draw the same pixels, and a changed key another picture.
    #[test]
    fn the_network_picture_is_drawn_again_when_what_it_shows_changes() {
        use crate::theme::BarStyle;
        let idle = |signal| Network { signal: Some(signal), ..net(true, false) };
        let busy = |signal| Network { sending: true, receiving: true, ..idle(signal) };
        // 7 and Vista: traffic changes nothing; a weaker signal does.
        for style in [BarStyle::Seven, BarStyle::Vista] {
            assert_eq!(network_shown(style, &idle(90)), network_shown(style, &busy(90)), "{style:?}: traffic is not drawn");
        }
        assert_ne!(network_shown(BarStyle::Seven, &idle(90)), network_shown(BarStyle::Seven, &idle(30)), "a weaker signal is");
        assert_eq!(seven_network(&idle(90), 16).pixels, seven_network(&busy(90), 16).pixels);
        assert_ne!(seven_network(&idle(90), 16).pixels, seven_network(&idle(30), 16).pixels);
        // The classic looks and XP: traffic lights the screens; the signal draws nothing.
        for style in [BarStyle::Classic, BarStyle::Xp] {
            assert_ne!(network_shown(style, &idle(90)), network_shown(style, &busy(90)), "{style:?}");
            assert_eq!(network_shown(style, &idle(90)), network_shown(style, &idle(30)), "{style:?}");
        }
        // XP: an adapter that went (no name, not connected) shows the cable's cross, not Wi-Fi's.
        let gone = Network { name: String::new(), ..net(false, false) };
        assert_ne!(network_shown(BarStyle::Xp, &net(false, false)), network_shown(BarStyle::Xp, &gone));
        assert_ne!(xp_network(&net(false, false)).pixels, xp_network(&gone).pixels);
    }

    #[test]
    fn xp_shows_its_own_pictures_of_the_classic_table() {
        use ClassicWindow::*;
        for kind in [Notepad, Folder, MyDocuments, MyComputer, RecycleBin, ControlPanel] {
            let xp = xp_window(kind, 16);
            assert_eq!((xp.width, xp.height), (16, 16));
            assert_ne!(xp.pixels, crate::window_icons::icon(Era::Win2000, kind).pixels, "{kind:?}");
        }
        assert_eq!(xp_window(Notepad, 32).pixels, xp_icons::icon(XpIcon::Notepad, 32).pixels);
        assert_eq!(xp_window(Folder, 16).pixels, xp_icons::icon(XpIcon::FolderOpen, 16).pixels);
        assert_eq!(xp_group(MyComputer, 16).pixels, xp_icons::icon(XpIcon::WindowsExplorer, 16).pixels);
        assert_eq!(xp_group(Notepad, 16).pixels, xp_window(Notepad, 16).pixels);
    }

    #[test]
    fn seven_shows_a_program_picture_per_slot() {
        use ClassicWindow::*;
        for n in [16, 24, 32, 40, 48, 64] {
            assert_eq!(seven_window(Folder, n).width, n);
            assert_eq!(seven_window(RecycleBin, n).pixels, seven_window(MyComputer, n).pixels);
            assert_ne!(seven_window(Notepad, n).pixels, seven_window(Folder, n).pixels);
        }
        assert_eq!(seven_media_player(32).width, 32);
    }

    #[test]
    fn xp_network_pictures_follow_the_connection_kind_and_activity() {
        let mut seen = Vec::new();
        for cable in [true, false] {
            for (connected, sending, receiving) in [(true, false, false), (true, true, false), (true, false, true), (true, true, true), (false, false, false)] {
                let n = Network { sending, receiving, ..net(connected, cable) };
                let p = xp_network(&n).pixels;
                assert!(!seen.contains(&p), "each state its own picture");
                seen.push(p);
            }
        }
        // No adapter at all: the cable's cross.
        let none = Network::default();
        assert_eq!(xp_network(&none).pixels, xp_network(&net(false, true)).pixels);
        assert_ne!(xp_speaker(true).pixels, xp_speaker(false).pixels);
    }

    /// 7's wireless picture shows the signal as bars, 7's own pictures (pnidui.dll 3021 to 3026);
    /// unknown, all five as before; a cable and a lost connection are as they were.
    #[test]
    fn seven_wireless_bars_follow_the_signal() {
        let wifi = |signal: Option<u8>| Network { signal, ..net(true, false) };
        assert_eq!(seven_network(&wifi(None), 16).pixels, sized(WIRELESS, 16).pixels, "unknown: five bars");
        let steps = [(0, 0), (1, 1), (19, 1), (20, 2), (39, 2), (40, 3), (59, 3), (60, 4), (79, 4), (80, 5), (100, 5)];
        for (q, bars) in steps {
            assert_eq!(seven_bars(Some(q)), bars, "{q}");
        }
        // The strength read (dBm) on Windows' documented scale: this PC's -82 dBm was quality 35 by
        // the current connection's answer (W10's probe), 36 by the scale.
        let scale = [(-120, 0), (-100, 0), (-99, 2), (-82, 36), (-75, 50), (-51, 98), (-50, 100), (-30, 100)];
        for (dbm, q) in scale {
            assert_eq!(quality_of_rssi(dbm), q, "{dbm} dBm");
        }
        let mut seen = Vec::new();
        for q in [0, 10, 30, 50, 70, 90] {
            for px in [16, 20, 24, 32] {
                assert_eq!(seven_network(&wifi(Some(q)), px).width, px);
            }
            let p = seven_network(&wifi(Some(q)), 16).pixels;
            assert!(!seen.contains(&p), "{q}: each bar count its own picture");
            seen.push(p);
        }
        assert_eq!(seven_network(&Network { signal: Some(10), ..net(true, true) }, 16).pixels, sized(WIRED, 16).pixels);
        assert_eq!(seven_network(&Network { signal: Some(10), ..net(false, false) }, 16).pixels, sized(WIRELESS_OFF, 16).pixels);
    }

    #[test]
    fn seven_speaker_steps_with_the_volume() {
        let at = |v: f32, m: bool| seven_speaker(v, m, 16).pixels;
        assert_ne!(at(0.0, false), at(0.1, false));
        assert_ne!(at(0.1, false), at(0.5, false));
        assert_ne!(at(0.5, false), at(0.9, false));
        assert_eq!(at(0.9, false), at(1.0, false));
        assert_ne!(at(0.9, true), at(0.9, false));
        for px in [16, 20, 24, 28, 32, 40] {
            assert_eq!(seven_speaker(0.5, false, px).width, px);
            assert_eq!(seven_network(&net(true, false), px).width, px);
            assert_eq!(seven_power(&Power { battery: true, percent: Some(50), ..Power::default() }, px).width, px);
        }
    }

    #[test]
    fn seven_battery_by_level_and_mains() {
        let at = |on_ac: Option<bool>, percent: Option<u8>| seven_power(&Power { battery: true, on_ac, percent, ..Power::default() }, 16).pixels;
        assert_ne!(at(Some(false), Some(90)), at(Some(false), Some(40)));
        assert_ne!(at(Some(false), Some(40)), at(Some(true), Some(40)), "the plug on mains");
        assert_ne!(at(Some(false), Some(8)), at(Some(false), Some(12)), "the warning at 10%");
        assert_ne!(at(Some(false), Some(4)), at(Some(false), Some(8)), "the cross at 5%");
        assert_ne!(at(None, None), at(Some(false), Some(0)));
        let frame = at(Some(false), Some(100));
        assert!(frame.iter().any(|p| p >> 24 == 255) && frame.iter().any(|p| p >> 24 == 0), "a picture with see-through around it");
    }
}
