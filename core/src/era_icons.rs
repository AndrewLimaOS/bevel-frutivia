//! The era pack's icon names (lot 10, 2026-12-17). Athrio's order, with
//! screenshots of the XP, 7, 95 and 98 Control Panels: no generic icons
//! anywhere in the Windows eras, the Control Panel included -- 100%
//! faithful to the eras. Faithful means the era's own icon, from the
//! person's own ISO, byte for byte, through the local asset pack
//! (`era_assets`): the extractor takes each icon group out of the era's
//! own shell files and writes it under the well-known name below, the
//! manifest pins it, and every surface asks the pack first. Only where
//! the pack has nothing does a surface fall back to its code-drawn or
//! measured picture, and that fallback is the documented no-pack mode,
//! never presented as the era's own.
//!
//! Names are `icons/<surface>-<thing>`: an applet is
//! `icons/applet-<catalogue id>`, a Control Panel category
//! `icons/category-<slug>`, a tray state `icons/tray-<thing>-<state>`,
//! a game `icons/game-<id>`. The extractor's lists mirror these names
//! per era; `era_assets::expected_names` carries the union each era's
//! medium actually holds.

use std::collections::HashMap;

use crate::fb::Icon;

/// The pack pictures a surface was handed, by well-known name. The host
/// loads them from the person's pack (verified against the manifest);
/// an empty map is the no-pack mode.
pub type PackIcons = HashMap<String, Icon>;

/// The pack name of a Control Panel applet's icon, by catalogue id.
pub fn applet_name(id: &str) -> String {
    format!("icons/applet-{id}")
}

/// The pack name of a Control Panel category's icon, by category slug.
pub fn category_name(slug: &str) -> String {
    format!("icons/category-{slug}")
}

/// The pack name of a tray icon in a state (`network-wifi-3`,
/// `volume-muted`, `battery-charging`, ...).
pub fn tray_name(thing_state: &str) -> String {
    format!("icons/tray-{thing_state}")
}

/// The pack name of a game's icon/box, by game id.
pub fn game_name(id: &str) -> String {
    format!("icons/game-{id}")
}

/// A pack picture at `size` square, scaled in memory only (the file on
/// disk stays byte for byte). `None` in the no-pack mode.
pub fn sized(icons: &PackIcons, name: &str, size: i32) -> Option<Icon> {
    icons.get(name).map(|icon| icon.downscaled(size))
}

/// The desktop/folder system pictures every era's pack carries (the
/// extractor's `_icons` / `_aero_icons`): My Computer/Computer, folder,
/// drive, network, Recycle Bin empty/full, Control Panel, Printers.
/// Athrio, 2026-12-21: "tem que usar tudo das ISOs assim que extrair" --
/// these were extracted but the desktop still drew its measured
/// pictures; now the pack's own stand first wherever they show.
pub const DESKTOP_NAMES: [&str; 8] = [
    "icons/my-computer",
    "icons/folder",
    "icons/drive",
    "icons/network",
    "icons/recycle-bin-empty",
    "icons/recycle-bin-full",
    "icons/control-panel",
    "icons/printers",
];

/// This process's desktop pack pictures, by era, as the host loaded
/// them from the person's pack (verified against the manifest). A
/// process-wide table because the core painters (desktop, folder
/// windows, Vista/7 desktop) ask from inside painting, as `icon_style`
/// does; the host refills it when a pack is built or the look changes,
/// so a fresh extraction is used at once, no restart.
static DESKTOP_PACK: std::sync::Mutex<Option<(crate::era_assets::PackEra, PackIcons)>> =
    std::sync::Mutex::new(None);

/// Hands the process the desktop pack pictures of `era` (empty: the
/// no-pack mode, code-drawn pictures stand).
pub fn set_desktop_pack(era: crate::era_assets::PackEra, icons: PackIcons) {
    if let Ok(mut guard) = DESKTOP_PACK.lock() {
        *guard = Some((era, icons));
    }
}

/// The pack's desktop picture `name` for `era` at `size`, or `None`
/// (no pack, another era loaded, or the pack has no such file).
pub fn desktop_pack_icon(era: crate::era_assets::PackEra, name: &str, size: i32) -> Option<Icon> {
    let guard = DESKTOP_PACK.lock().ok()?;
    let (loaded, icons) = guard.as_ref()?;
    if *loaded != era {
        return None;
    }
    sized(icons, name, size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::era_assets::valid_name;

    #[test]
    fn pack_icon_names_are_valid_asset_names() {
        for name in [
            applet_name("display"),
            applet_name("network"),
            category_name("appearance"),
            tray_name("network-wifi-3"),
            tray_name("volume-muted"),
            game_name("spider-solitaire"),
        ] {
            assert!(valid_name(&name), "{name}");
        }
        assert_eq!(applet_name("mouse"), "icons/applet-mouse");
        assert_eq!(tray_name("battery-low"), "icons/tray-battery-low");
    }

    #[test]
    fn desktop_pack_icon_is_the_loaded_eras_only() {
        let mut icons = PackIcons::new();
        icons.insert(
            "icons/my-computer".to_string(),
            Icon { width: 48, height: 48, pixels: vec![0xFF445566; 48 * 48] },
        );
        set_desktop_pack(crate::era_assets::PackEra::Vista, icons);
        let icon = desktop_pack_icon(crate::era_assets::PackEra::Vista, "icons/my-computer", 32)
            .expect("the Vista pack's Computer");
        assert_eq!((icon.width, icon.height), (32, 32));
        assert!(
            desktop_pack_icon(crate::era_assets::PackEra::Seven, "icons/my-computer", 32).is_none(),
            "another era's pack never stands in"
        );
        set_desktop_pack(crate::era_assets::PackEra::Vista, PackIcons::new());
        assert!(desktop_pack_icon(crate::era_assets::PackEra::Vista, "icons/my-computer", 32).is_none());
    }

    #[test]
    fn sized_scales_in_memory_and_absent_is_none() {
        let mut icons = PackIcons::new();
        icons.insert(applet_name("mouse"), Icon { width: 48, height: 48, pixels: vec![0xFF112233; 48 * 48] });
        let small = sized(&icons, &applet_name("mouse"), 32).expect("present");
        assert_eq!((small.width, small.height), (32, 32));
        assert!(sized(&icons, &applet_name("keyboard"), 32).is_none(), "no pack, no picture");
    }
}

/// The tray network picture's pack name for a state (lot 10): classic
/// eras show their own connected/activity/disconnected pictures (no
/// invented Wi-Fi); Vista/7 show wired, the wireless bars, or the
/// disconnected/limited marks.
pub fn tray_network_name(style: crate::theme::BarStyle, network: &crate::status::Network) -> String {
    use crate::theme::BarStyle as Era;
    let state = match style {
        Era::Vista | Era::Seven => {
            if !network.connected {
                "network-disconnected".to_string()
            } else if network.cable {
                "network-wired".to_string()
            } else {
                format!("network-wifi-{}", crate::style_pictures::seven_bars(network.signal))
            }
        }
        _ => {
            if !network.connected {
                "network-disconnected".to_string()
            } else if network.sending && network.receiving {
                "network-both".to_string()
            } else if network.sending {
                "network-send".to_string()
            } else if network.receiving {
                "network-receive".to_string()
            } else {
                "network-idle".to_string()
            }
        }
    };
    tray_name(&state)
}

/// The tray speaker's pack name: muted, or the level's waves.
pub fn tray_volume_name(level: f32, muted: bool) -> String {
    tray_name(if muted || level <= 0.0 {
        "volume-muted"
    } else if level < 0.34 {
        "volume-low"
    } else if level < 0.67 {
        "volume-medium"
    } else {
        "volume-high"
    })
}

/// The tray power picture's pack name: charge in eighths, charging, AC.
pub fn tray_power_name(power: &crate::status::Power) -> String {
    if power.charging {
        return tray_name("power-charging");
    }
    if power.on_ac == Some(true) && !power.battery {
        return tray_name("power-ac");
    }
    let eighth = power.percent.map_or(8, |p| ((u32::from(p) * 8) / 100).min(8));
    tray_name(&format!("power-{eighth}"))
}
