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

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/tmp/painel-por-era".to_string());
    std::fs::create_dir_all(&dir).expect("the output folder");
    for (slug, look) in [
        ("windows-3-1", Look::Win31),
        ("windows-95", Look::Win95),
        ("windows-xp", Look::Xp),
        ("windows-vista", Look::Vista),
        ("windows-7", Look::Seven),
    ] {
        let form = ControlPanelWindow::new(look);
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
        let path = format!("{dir}/painel-{slug}.png");
        write_png(&path, &composed);
        println!("{path} {}x{}", composed.width, composed.height);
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
