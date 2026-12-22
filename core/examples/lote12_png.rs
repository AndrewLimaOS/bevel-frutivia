//! Lot 12 renders: the ISO request, Vista/7 glass over a busy
//! backdrop, and the Personalize window with pack previews.
//! `cargo run -p bevel-core --example lote12_png -- <out-dir> [pack-root]`

use bevel_core::aero_frame::{self, Button, Era, PlacedButton};
use bevel_core::era_assets::{self, PackEra};
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::glass;
use bevel_core::iso_request::{self, Request};
use bevel_core::personalize::{self, Personalize};
use bevel_core::text::Fonts;

fn pack_picture(root: Option<&str>, era: PackEra, name: &str) -> Option<Icon> {
    let root = root?;
    let dir = format!("{root}/{}", era.dir());
    let manifest = std::fs::read_to_string(format!("{dir}/manifest.txt")).ok()?;
    let (manifest, _) = era_assets::parse_manifest(&manifest);
    let file = manifest.file(name)?;
    let bytes = std::fs::read(format!("{dir}/{file}")).ok()?;
    if manifest.sha256(name) != Some(bevel_core::package::sha256(&bytes)) {
        return None;
    }
    let picture = era_assets::decode_bmp(&bytes)
        .or_else(|| era_assets::decode_ico(&bytes, 256))
        .or_else(|| bevel_core::jpeg::decode(&bytes))?;
    Some(Icon { width: picture.width, height: picture.height, pixels: picture.pixels })
}

fn busy_backdrop(pack: Option<&str>, era: PackEra) -> Framebuffer {
    let mut fb = Framebuffer::new(1280, 720, 0xFF20_4060);
    if let Some(wallpaper) = pack_picture(pack, era, "wallpaper/default") {
        for y in 0..720 {
            for x in 0..1280 {
                let sx = x * wallpaper.width / 1280;
                let sy = y * wallpaper.height / 720;
                fb.set(x, y, wallpaper.pixels[(sy * wallpaper.width + sx) as usize] | 0xFF00_0000);
            }
        }
    }
    // Busy shapes over it, so the blur has something to prove.
    for i in 0..40 {
        let (x, y) = ((i * 173) % 1180, (i * 131) % 640);
        fb.fill(Rect::new(x, y, 90, 60), 0xFF00_0000 | ((i as u32).wrapping_mul(2654435761) & 0xFF_FFFF));
    }
    fb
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
    println!("{path}");
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/tmp/lote12-renders".to_string());
    let pack = std::env::args().nth(2);
    std::fs::create_dir_all(&dir).expect("the output folder");
    let regular = bevel_core::text::segoe(12, false).clone();
    let bold = bevel_core::text::segoe_bold(12).clone();
    let fonts = Fonts { regular: &regular, bold: &bold };

    // The ISO request, every pack ready, Vista the active era (the
    // last ISO picked applies on Continue, 2026-12-22).
    let mut request = Request::new(&iso_request::ERAS);
    request.choose(PackEra::Vista, "/home/user/isos/windows-vista.iso".to_string());
    request.built(PackEra::Vista, Ok(()));
    // With its era frame and caption buttons (2026-12-22), at the
    // size it opens and maximized.
    for (name, size, maximized) in [
        ("iso-request-lote12.png", iso_request::DEFAULT_SIZE, false),
        ("iso-request-maximized.png", (1280, 800), true),
    ] {
        let mut fb = Framebuffer::new(size.0, size.1, 0);
        let layout = iso_request::layout(&request, iso_request::content_rect(size, maximized));
        iso_request::paint_window(
            &mut fb,
            &bevel_core::theme::WIN2000,
            &fonts,
            &request,
            &layout,
            true,
            None,
            maximized,
        );
        write_png(&format!("{dir}/{name}"), &fb);
    }

    // Vista and 7 glass over a busy backdrop.
    for (slug, era, pack_era) in [("vista", Era::Vista, PackEra::Vista), ("win7", Era::Seven, PackEra::Seven)] {
        let mut screen = busy_backdrop(pack.as_deref(), pack_era);
        let (wx, wy, ww, wh) = (240, 150, 800, 460);
        let mut window = Framebuffer::new(ww, wh, 0xFFFF_FFFF);
        window.fill(Rect::new(8, 30, ww - 16, wh - 38), 0xFFFF_FFFF);
        fonts.regular.draw(&mut window, 28, 60, "Glass over a busy backdrop: blur, reflection, colourisation, caption glow.", 0xFF22_2222);
        fonts.regular.draw(&mut window, 28, 84, "Our own window only — no injection, no system file touched.", 0xFF22_2222);
        let settings = glass::Settings::default();
        let glass_pic = glass::window_glass(&screen, wx, wy, ww, wh, &settings);
        let inside = aero_frame::client(ww, wh);
        glass::lay_frame(&mut window, &glass_pic, inside);
        let placed: Vec<PlacedButton> = aero_frame::buttons(era, ww, true, Some(Button::Maximize))
            .into_iter()
            .map(|(button, rect)| PlacedButton { button, rect, enabled: true, pressed: false })
            .collect();
        let title = if slug == "vista" { "Windows Vista — Aero glass" } else { "Windows 7 — Aero glass" };
        aero_frame::paint_placed_glass(&mut window, era, title, None, true, &placed, None, &settings, inside);
        screen.blit(&window, wx, wy);
        write_png(&format!("{dir}/glass-{slug}-lote12.png"), &screen);
    }

    // Personalize (Windows 7) with pack previews.
    let themes = personalize::catalog(true);
    let previews: Vec<Option<Icon>> = themes
        .iter()
        .map(|theme| theme.wallpapers.first().and_then(|name| pack_picture(pack.as_deref(), PackEra::Seven, name)))
        .collect();
    let preview_refs: Vec<Option<&Icon>> = previews.iter().map(|p| p.as_ref()).collect();
    let personalize = Personalize { themes, chosen: 4 };
    let mut fb = Framebuffer::new(720, 560, 0);
    personalize.paint(&mut fb, &fonts, &preview_refs);
    write_png(&format!("{dir}/personalize-win7-lote12.png"), &fb);
}
