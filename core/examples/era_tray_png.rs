//! Renders the era battery/network tray flyouts (XP/Vista/7) side by
//! side: `cargo run -p bevel-core --example era_tray_png -- <dir>`.

use bevel_core::era_tray::{paint_battery, paint_network, TrayEra, HEIGHT, WIDTH};
use bevel_core::fb::Framebuffer;
use bevel_core::status::{Network, Power};

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/tmp/era-tray".to_string());
    std::fs::create_dir_all(&dir).expect("the output folder");
    let power = Power { battery: true, on_ac: Some(false), charging: false, percent: Some(64), seconds_left: Some(5400) };
    let net = Network {
        connected: true, name: "Wi-Fi (Home)".into(), cable: false, speed_bps: 0,
        sent_packets: 0, received_packets: 0, sending: false, receiving: false, signal: Some(80),
    };
    let eras = [("xp", TrayEra::Xp), ("vista", TrayEra::Vista), ("win7", TrayEra::Seven)];
    let mut sheet = Framebuffer::new(WIDTH * 3 + 32, HEIGHT * 2 + 24, 0xFF202830);
    for (i, (_, era)) in eras.iter().enumerate() {
        blit(&mut sheet, &paint_battery(*era, &power), 8 + i as i32 * (WIDTH + 8), 8);
        blit(&mut sheet, &paint_network(*era, &net), 8 + i as i32 * (WIDTH + 8), HEIGHT + 16);
    }
    let path = format!("{dir}/era-tray-flyouts.png");
    write_png(&path, &sheet);
    println!("{path} {}x{}", sheet.width, sheet.height);
}

fn blit(dst: &mut Framebuffer, src: &Framebuffer, x: i32, y: i32) {
    for row in 0..src.height {
        for col in 0..src.width {
            dst.set(x + col, y + row, src.get(col, row));
        }
    }
}

fn write_png(path: &str, fb: &Framebuffer) {
    let file = std::fs::File::create(path).expect("the PNG file");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), fb.width as u32, fb.height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("the PNG header");
    let mut rgba = Vec::with_capacity((fb.width * fb.height * 4) as usize);
    for y in 0..fb.height {
        for x in 0..fb.width {
            let px = fb.get(x, y);
            rgba.extend_from_slice(&[(px >> 16) as u8, (px >> 8) as u8, px as u8, (px >> 24) as u8]);
        }
    }
    writer.write_image_data(&rgba).expect("the PNG data");
}
