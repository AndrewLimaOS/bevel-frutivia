//! Renders Vista's and 7's own Explorer (`folder::later`) and the
//! ISO selector's window buttons under each Aero frame, side by
//! side, for Athrio to check (2026-12-22): `cargo run -p bevel-core
//! --example later_png -- <dir>`. A render of the drawing code, not
//! a screenshot; no Microsoft asset (pack icons only when a pack is
//! mounted, which a render has not).

use bevel_core::desktop_icons::{Item, Picture};
use bevel_core::fb::Framebuffer;
use bevel_core::folder::{FolderWindow, later::Later};
use bevel_core::kit::Form;
use bevel_core::text::Fonts;
use bevel_core::theme::{Era, theme};

fn item(name: &str, folder: bool) -> Item {
    Item {
        id: name.to_string(),
        name: name.to_string(),
        picture: Picture::Folder,
        shortcut: false,
        folder,
        type_name: if folder { "File folder".into() } else { "Text Document".into() },
        size: 2048,
        modified: 0,
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/tmp/later".to_string());
    std::fs::create_dir_all(&dir).expect("the output folder");
    let theme = theme(Era::Win2000);
    let regular = bevel_core::text::stored(theme.font_face, theme.font_px, false).expect("Tahoma");
    let bold = bevel_core::text::stored(theme.font_face, theme.font_px, true).expect("Tahoma bold");
    let fonts = Fonts { regular: &regular, bold: &bold };
    let glass = bevel_core::seven::glass::Colorization::default().opaque();
    let mut halves = Vec::new();
    for (slug, later, era) in [
        ("vista", Later::Vista, bevel_core::aero_frame::Era::Vista),
        ("win7", Later::Seven, bevel_core::aero_frame::Era::Seven),
    ] {
        let mut form = FolderWindow::new(Era::Win2000, "Documents", bevel_core::folder::tree_art::explorer(Era::Win2000), true, (980, 640));
        form.place_name = "Documents".into();
        form.set_later(Some(later));
        form.set_font(&regular);
        form.set_items(vec![
            item("Frutivia", true),
            item("Jack'o-Razor", true),
            item("Zynx", true),
            item("notas.txt", false),
            item("lista-de-compras.txt", false),
        ]);
        let (w, h) = form.size();
        let mut fb = Framebuffer::new(w, h, 0xFF00_0000);
        let ((), recs) = bevel_core::luna::record(|| form.paint(&mut fb, theme, &fonts));
        let rec = bevel_core::luna::window_frame(recs, (w, h)).expect("the frame record");
        let composed = bevel_core::aero_frame::compose(&fb, &rec, era, None, None, glass);
        let path = format!("{dir}/explorer-{slug}.png");
        write_png(&path, &composed);
        println!("{path} {}x{}", composed.width, composed.height);
        halves.push(composed);
    }
    // Side by side: Vista left, 7 right.
    let (a, b) = (&halves[0], &halves[1]);
    let mut both = Framebuffer::new(a.width + b.width + 16, a.height.max(b.height), 0xFF20_2020);
    both.blit(a, 0, 0);
    both.blit(b, a.width + 16, 0);
    let path = format!("{dir}/explorer-vista-e-7-lado-a-lado.png");
    write_png(&path, &both);
    println!("{path} {}x{}", both.width, both.height);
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
