//! Renders Vista/7 windows wearing the caption bitmaps cut from the
//! person's own aero.msstyles (Athrio, 2026-12-23): a Welcome-style
//! window (minimize/maximize/close) and a property sheet (help/close
//! Vista, close alone 7), each era, from BMP crops the extractor made.
//! Usage: caption_png <vista-caption-dir> <win7-caption-dir> <out-dir>
//! The crops are the owner's ISO art, local only -- never committed.

use bevel_core::aero_frame::{self, Button, Era};
use bevel_core::era_icons::PackIcons;
use bevel_core::fb::{Framebuffer, Icon, Rect};

fn load(dir: &str) -> PackIcons {
    let mut icons = PackIcons::new();
    for name in aero_frame::CAPTION_NAMES {
        let file = format!("{dir}/{}.bmp", name.trim_start_matches("caption/"));
        if let Ok(bytes) = std::fs::read(&file)
            && let Some(pic) = bevel_core::era_assets::decode_bmp(&bytes)
        {
            icons.insert(
                name.to_string(),
                Icon { width: pic.width, height: pic.height, pixels: pic.pixels },
            );
        }
    }
    icons
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (vista_dir, win7_dir, out) = (&args[1], &args[2], &args[3]);
    std::fs::create_dir_all(out).expect("the output folder");
    let glass = bevel_core::seven::glass::Colorization::default().opaque();
    for (slug, era, dir) in [("vista", Era::Vista, vista_dir), ("win7", Era::Seven, win7_dir)] {
        let pack = load(dir);
        println!("{slug}: {} caption pictures", pack.len());
        aero_frame::set_caption_pack(era, pack);
        // Welcome-style window, close hot.
        let mut fb = Framebuffer::new(460, 300, 0xFFF0_F0F0);
        aero_frame::paint(
            &mut fb, era, "Welcome to Bevel95", None, true, true,
            Some(Button::Maximize), Some(Button::Close), None, glass,
        );
        write_png(&format!("{out}/caption-{slug}-welcome.png"), &fb);
        // Property sheet through aero_controls::frame (help+close Vista,
        // close alone 7), inactive second sheet below.
        let mut sheet = Framebuffer::new(414, 300, 0xFFF0_F0F0);
        let mut glass_fb = Framebuffer::new(414, 300, glass);
        let g = bevel_core::aero_controls::Glass {
            glass: std::mem::take(&mut glass_fb),
            at: (0, 0),
            screen: (1920, 1080),
            basic: false,
            active: true,
            era,
        };
        let close = bevel_core::aero_controls::close_button_era(414, false, era);
        bevel_core::aero_controls::frame(&mut sheet, &g, "Bevel95 Settings", (close, false));
        write_png(&format!("{out}/caption-{slug}-settings.png"), &sheet);
        // Basic (Aero off) sheet.
        let mut basic = Framebuffer::new(414, 300, 0xFFF0_F0F0);
        let g = bevel_core::aero_controls::Glass { basic: true, ..g };
        let close = bevel_core::aero_controls::close_button_era(414, true, era);
        bevel_core::aero_controls::frame(&mut basic, &g, "Bevel95 Settings", (close, false));
        write_png(&format!("{out}/caption-{slug}-basic.png"), &basic);
        let _ = Rect::new(0, 0, 0, 0);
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
    println!("{path} {}x{}", fb.width, fb.height);
}
