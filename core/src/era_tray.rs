//! Era tray flyouts for battery and network (Athrio, 2026-12-23):
//! XP, Vista and 7 each get their own panel from our bar -- never
//! Windows 11's quick-settings flyout. Volume keeps its own flyouts
//! (classic control on XP, the Aero flyout on Vista/7); this module
//! paints the battery and network panels in each era's dress, with
//! the state Windows itself reports (`status::Power`/`Network`).
//! Icons in the bar already come from the extracted pack when one is
//! mounted; the panels name the host settings link at the foot, the
//! one place the host still opens (named, not silent).

use crate::fb::{Framebuffer, Rect};
use crate::status::{Network, Power};
use crate::text::{segoe, segoe_bold, tahoma_cleartype};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEra {
    Xp,
    Vista,
    Seven,
}

impl TrayEra {
    pub fn name(self) -> &'static str {
        match self {
            TrayEra::Xp => "Windows XP",
            TrayEra::Vista => "Windows Vista",
            TrayEra::Seven => "Windows 7",
        }
    }
}

pub const WIDTH: i32 = 300;
pub const HEIGHT: i32 = 168;
/// The foot link's row (opens the host's own settings, named).
pub const LINK: Rect = Rect { x: 12, y: HEIGHT - 30, w: WIDTH - 24, h: 20 };

struct Dress {
    bg: u32,
    head: u32,
    head_text: u32,
    text: u32,
    dim: u32,
    link: u32,
    bar_bg: u32,
    bar_fill: u32,
    border: u32,
}

fn dress(era: TrayEra) -> Dress {
    match era {
        // XP: Luna blue head over the warm dialog face.
        TrayEra::Xp => Dress {
            bg: 0xFFECE9D8, head: 0xFF245EDC, head_text: 0xFFFFFFFF, text: 0xFF000000,
            dim: 0xFF444444, link: 0xFF0033CC, bar_bg: 0xFFFFFFFF, bar_fill: 0xFF3C9A3C,
            border: 0xFF0831D9,
        },
        // Vista: dark glass head, teal accent (measured command bar).
        TrayEra::Vista => Dress {
            bg: 0xFFF0F4F8, head: 0xFF2E4A5E, head_text: 0xFFFFFFFF, text: 0xFF10202E,
            dim: 0xFF4A5A68, link: 0xFF0066AA, bar_bg: 0xFFD8E2EA, bar_fill: 0xFF2E9E8F,
            border: 0xFF5E7A8E,
        },
        // 7: pale Aero panel, blue accent.
        TrayEra::Seven => Dress {
            bg: 0xFFF4F8FC, head: 0xFFDCEAF6, head_text: 0xFF10365E, text: 0xFF10202E,
            dim: 0xFF4A5A68, link: 0xFF0066CC, bar_bg: 0xFFD8E2EA, bar_fill: 0xFF3C9A3C,
            border: 0xFF8EAAC4,
        },
    }
}

fn frame(fb: &mut Framebuffer, era: TrayEra, title: &str) {
    let d = dress(era);
    fb.fill(Rect::new(0, 0, WIDTH, HEIGHT), d.bg);
    fb.fill(Rect::new(0, 0, WIDTH, 34), d.head);
    fb.fill(Rect::new(0, 0, WIDTH, 1), d.border);
    fb.fill(Rect::new(0, HEIGHT - 1, WIDTH, 1), d.border);
    fb.fill(Rect::new(0, 0, 1, HEIGHT), d.border);
    fb.fill(Rect::new(WIDTH - 1, 0, 1, HEIGHT), d.border);
    let font = if era == TrayEra::Xp { tahoma_cleartype(true) } else { segoe_bold(13) };
    font.draw(fb, 12, 9, title, d.head_text);
    let small = if era == TrayEra::Xp { tahoma_cleartype(false) } else { segoe(11, false) };
    small.draw(fb, WIDTH - 12 - small.measure(era.name()), 11, era.name(), d.head_text);
}

fn line(fb: &mut Framebuffer, era: TrayEra, y: i32, text: &str, color: u32) {
    let font = if era == TrayEra::Xp { tahoma_cleartype(false) } else { segoe(12, false) };
    font.draw(fb, 12, y, text, color);
}

fn foot(fb: &mut Framebuffer, era: TrayEra, text: &str) {
    let d = dress(era);
    line(fb, era, LINK.y + 2, text, d.link);
}

/// The battery panel: percent, charge state, time left, a charge bar.
pub fn paint_battery(era: TrayEra, power: &Power) -> Framebuffer {
    let d = dress(era);
    let mut fb = Framebuffer::new(WIDTH, HEIGHT, d.bg);
    frame(&mut fb, era, "Battery");
    let pct = power.percent.map_or_else(|| "--%".to_string(), |p| format!("{p}%"));
    let state = if power.charging {
        "Charging"
    } else if power.on_ac == Some(true) {
        "Plugged in, not charging"
    } else if power.on_ac == Some(false) {
        "On battery"
    } else {
        "Power state unknown"
    };
    line(&mut fb, era, 48, &format!("{pct}  {state}"), d.text);
    // Charge bar.
    let bar = Rect::new(12, 74, WIDTH - 24, 16);
    fb.fill(bar, d.bar_bg);
    fb.fill(Rect::new(bar.x, bar.y, bar.w, 1), d.border);
    fb.fill(Rect::new(bar.x, bar.y + bar.h - 1, bar.w, 1), d.border);
    if let Some(p) = power.percent {
        let fill = (bar.w - 2) * i32::from(p.min(100)) / 100;
        let color = if p <= 10 { 0xFFC42B1C } else if p <= 25 { 0xFFE8A33D } else { d.bar_fill };
        fb.fill(Rect::new(bar.x + 1, bar.y + 1, fill, bar.h - 2), color);
    }
    let left = match power.seconds_left {
        Some(s) if power.on_ac == Some(false) => {
            format!("{} h {:02} min remaining", s / 3600, (s % 3600) / 60)
        }
        _ => String::new(),
    };
    if !left.is_empty() {
        line(&mut fb, era, 100, &left, d.dim);
    }
    foot(&mut fb, era, "Power options (Windows settings)...");
    fb
}

/// The network panel: connection name, state, signal/speed.
pub fn paint_network(era: TrayEra, net: &Network) -> Framebuffer {
    let d = dress(era);
    let mut fb = Framebuffer::new(WIDTH, HEIGHT, d.bg);
    frame(&mut fb, era, "Network");
    let name = if net.name.is_empty() { "No connection" } else { &net.name };
    line(&mut fb, era, 48, name, d.text);
    let state = if net.connected {
        "Connected"
    } else if net.cable {
        "Network cable unplugged"
    } else {
        "Not connected"
    };
    line(&mut fb, era, 72, state, d.dim);
    if let Some(signal) = net.signal {
        // Signal bars, as Vista/7 showed them.
        for i in 0..5 {
            let h = 6 + i * 4;
            let on = signal >= (i as u8 + 1) * 20 - 10;
            fb.fill(
                Rect::new(12 + i * 12, 118 - h, 8, h),
                if on { d.bar_fill } else { d.bar_bg },
            );
        }
        line(&mut fb, era, 122, &format!("Signal: {signal}%"), d.dim);
    } else if net.speed_bps > 0 {
        line(&mut fb, era, 96, &format!("Speed: {} Mbps", net.speed_bps / 1_000_000), d.dim);
    }
    foot(&mut fb, era, "Network settings (Windows)...");
    fb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_and_network_paint_every_era() {
        let power = Power { battery: true, on_ac: Some(false), charging: false, percent: Some(64), seconds_left: Some(5400) };
        let net = Network { connected: true, name: "Wi-Fi (Home)".into(), cable: false, speed_bps: 0, sent_packets: 0, received_packets: 0, sending: false, receiving: false, signal: Some(80) };
        for era in [TrayEra::Xp, TrayEra::Vista, TrayEra::Seven] {
            for fb in [paint_battery(era, &power), paint_network(era, &net)] {
                assert_eq!((fb.width, fb.height), (WIDTH, HEIGHT));
                // The head band is painted, not blank.
                assert_ne!(fb.get(4, 4), fb.get(4, 60));
            }
        }
    }
}
