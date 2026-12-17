//! Renders the Control Panel of each era to PNGs for looking at (lot 9):
//! `cargo run -p bevel-core --example control_panel_png -- <dir>` writes
//! 3.1, 95, XP, Vista and 7, each composed as the Windows host composes it
//! (classic frame, Luna over XP, Aero over Vista/7). Renders of the drawing
//! code, not screenshots of a running Windows; nothing here is a Microsoft
//! asset — every frame and icon is drawn by code.

use bevel_core::control_panel::{ControlPanelWindow, Look};
use bevel_core::fb::Framebuffer;
use bevel_core::kit::Form;
use bevel_core::text::Fonts;
use bevel_core::theme::{Era, theme};

/// The person's era pack icons, verified against its manifest (lot 10):
/// renders with them are local proof for the owner, never committed.
fn pack_icons(root: &str, era: bevel_core::era_assets::PackEra) -> bevel_core::era_icons::PackIcons {
    let dir = format!("{root}/{}", era.dir());
    let Ok(text) = std::fs::read_to_string(format!("{dir}/manifest.txt")) else {
        return Default::default();
    };
    let (manifest, _) = bevel_core::era_assets::parse_manifest(&text);
    let mut icons = bevel_core::era_icons::PackIcons::new();
    for name in manifest.names() {
        let (Some(file), Some(want)) = (manifest.file(name), manifest.sha256(name)) else { continue };
        let Ok(bytes) = std::fs::read(format!("{dir}/{file}")) else { continue };
        if bevel_core::package::sha256(&bytes) != want {
            continue;
        }
        if let Some(picture) = bevel_core::era_assets::decode_ico(&bytes, 48) {
            icons.insert(
                name.to_string(),
                bevel_core::fb::Icon { width: picture.width, height: picture.height, pixels: picture.pixels },
            );
        }
    }
    icons
}

fn pack_era(look: Look) -> bevel_core::era_assets::PackEra {
    use bevel_core::era_assets::PackEra;
    match look {
        Look::Win31 => PackEra::Win31,
        Look::Win95 => PackEra::Win95,
        Look::Win98 => PackEra::Win98,
        Look::Win2000 => PackEra::Win2000,
        Look::Xp => PackEra::Xp,
        Look::Vista => PackEra::Vista,
        Look::Seven => PackEra::Seven,
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/tmp/painel-por-era".to_string());
    let pack_root = std::env::args().nth(2);
    std::fs::create_dir_all(&dir).expect("the output folder");
    for (slug, look) in [
        ("windows-3-1", Look::Win31),
        ("windows-95", Look::Win95),
        ("windows-xp", Look::Xp),
        ("windows-vista", Look::Vista),
        ("windows-7", Look::Seven),
    ] {
        let mut form = ControlPanelWindow::new(look);
        let mut suffix = "";
        if let Some(root) = &pack_root {
            let icons = pack_icons(root, pack_era(look));
            if !icons.is_empty() {
                println!("{slug}: {} pack icons", icons.len());
                form.set_pack_icons(icons);
                suffix = "-pacote";
            }
        }
        let era = look.era();
        let theme = theme(era);
        let face = if era == Era::Win2000 { "Tahoma" } else { "MS Sans Serif" };
        let regular = bevel_core::text::stored(face, theme.font_px, false).expect("the era's letters");
        let bold = bevel_core::text::stored(face, theme.font_px, true).expect("the era's bold letters");
        let fonts = Fonts { regular: &regular, bold: &bold };
        let (w, h) = form.size();
        let mut fb = Framebuffer::new(w, h, 0xFF00_0000);
        let composed = match look {
            Look::Xp => {
                let ((), recs) = bevel_core::luna::record(|| form.paint(&mut fb, theme, &fonts));
                let rec = bevel_core::luna::window_frame(recs, (w, h)).expect("the form's frame record");
                let mut out = Framebuffer::new(w, h + rec.taller(), 0xFF00_0000);
                out.blit(&fb, 0, rec.taller());
                bevel_core::luna::paint(&mut out, &rec, None, &regular);
                out
            }
            Look::Vista | Look::Seven => {
                let aero = if look == Look::Vista { bevel_core::aero_frame::Era::Vista } else { bevel_core::aero_frame::Era::Seven };
                let ((), recs) = bevel_core::luna::record(|| form.paint(&mut fb, theme, &fonts));
                let rec = bevel_core::luna::window_frame(recs, (w, h)).expect("the form's frame record");
                let glass = bevel_core::seven::glass::Colorization::default().opaque();
                bevel_core::aero_frame::compose(&fb, &rec, aero, None, None, glass)
            }
            _ => {
                form.paint(&mut fb, theme, &fonts);
                fb
            }
        };
        let path = format!("{dir}/painel-{slug}{suffix}.png");
        write_png(&path, &composed);
        println!("{path} {}x{}", composed.width, composed.height);
    }
    extra_renders(&dir, &pack_root);
}

fn extra_renders(dir: &str, pack_root: &Option<String>) {
    use bevel_core::games_explorer::{GamesExplorerWindow, GamesLook};
    let theme = theme(Era::Win2000);
    let regular = bevel_core::text::stored("MS Sans Serif", theme.font_px, false).expect("letters");
    let bold = bevel_core::text::stored("MS Sans Serif", theme.font_px, true).expect("letters");
    let fonts = Fonts { regular: &regular, bold: &bold };
    // Games Explorer (7), with the pack where given.
    let mut games = GamesExplorerWindow::new(GamesLook::Seven, bevel_core::games_explorer::default_rows(|_| false));
    let mut suffix = "";
    if let Some(root) = pack_root {
        let icons = pack_icons(root, bevel_core::era_assets::PackEra::Seven);
        if !icons.is_empty() {
            games.set_pack_icons(icons);
            suffix = "-pacote";
        }
    }
    let (w, h) = games.size();
    let mut fb = Framebuffer::new(w, h, 0xFF00_0000);
    let ((), recs) = bevel_core::luna::record(|| games.paint(&mut fb, theme, &fonts));
    let rec = bevel_core::luna::window_frame(recs, (w, h)).expect("frame record");
    let glass = bevel_core::seven::glass::Colorization::default().opaque();
    let composed = bevel_core::aero_frame::compose(&fb, &rec, bevel_core::aero_frame::Era::Seven, None, None, glass);
    write_png(&format!("{dir}/games-explorer-7{suffix}.png"), &composed);
    // The clock flyout (7).
    let now = bevel_core::datetime::Moment { year: 2026, month: 12, day: 17, hour: 16, minute: 59, second: 32 };
    let flyout = bevel_core::clock_flyout::ClockFlyout::for_era(now, false);
    let mut fb = Framebuffer::new(320, 300, 0xFF00_0000);
    flyout.paint_content(&mut fb, &fonts);
    write_png(&format!("{dir}/relogio-7.png"), &fb);
    // Tray states (Vista/7): network/Wi-Fi bars, volume, power, from the pack.
    if let Some(root) = pack_root {
        for (slug, era) in [("vista", bevel_core::era_assets::PackEra::Vista), ("7", bevel_core::era_assets::PackEra::Seven)] {
            let icons = pack_icons(root, era);
            if icons.is_empty() {
                continue;
            }
            let names = [
                "icons/tray-network-wired", "icons/tray-network-wifi-5", "icons/tray-network-wifi-3",
                "icons/tray-network-wifi-1", "icons/tray-network-disconnected", "icons/tray-volume-high",
                "icons/tray-volume-muted", "icons/tray-power-8", "icons/tray-power-charging",
                "icons/tray-action-center", "icons/tray-hidden-arrow",
            ];
            let mut fb = Framebuffer::new(360, 64, 0xFF1B3A5C);
            fonts.regular.draw(&mut fb, 10, 6, &format!("Bandeja {slug} (pacote da ISO) 16:59"), 0xFFFFFFFF);
            let mut x = 10;
            for name in names {
                if let Some(icon) = bevel_core::era_icons::sized(&icons, name, 32) {
                    fb.draw_icon(&icon, x, 26);
                }
                x += 32;
            }
            write_png(&format!("{dir}/bandeja-{slug}-pacote.png"), &fb);
        }
    }
}

fn write_png(path: &str, fb: &Framebuffer) {
    let file = std::fs::File::create(path).expect("the PNG file");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), fb.width as u32, fb.height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("the PNG header");
    let mut rgba = Vec::with_capacity(fb.pixels.len() * 4);
    for &p in &fb.pixels {
        rgba.extend_from_slice(&[((p >> 16) & 0xFF) as u8, ((p >> 8) & 0xFF) as u8, (p & 0xFF) as u8, 0xFF]);
    }
    writer.write_image_data(&rgba).expect("the PNG pixels");
}
