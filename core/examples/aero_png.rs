//! Renders the Control Panel window with the Vista and 7 Aero frames to PNGs
//! for looking at: `cargo run -p bevel-core --example aero_png -- /tmp/aero`
//! writes one picture per era, the classic picture the form painted with
//! `aero_frame::compose` round it exactly as the Windows host composes it
//! (lot 6), the glass the default colorization made opaque. It is a render
//! of the drawing code, not a screenshot of a running Windows. Nothing here
//! is a Microsoft asset: the frame is drawn by code from measured geometry.

use bevel_core::control_panel::{ControlPanelWindow, Look};
use bevel_core::fb::Framebuffer;
use bevel_core::kit::Form;
use bevel_core::text::Fonts;
use bevel_core::theme::{Era, theme};

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/tmp/aero".to_string());
    std::fs::create_dir_all(&dir).expect("the output folder");
    let theme = theme(Era::Win2000);
    let regular = bevel_core::text::stored(theme.font_face, theme.font_px, false).expect("Tahoma");
    let bold = bevel_core::text::stored(theme.font_face, theme.font_px, true).expect("Tahoma bold");
    let fonts = Fonts { regular: &regular, bold: &bold };
    let glass = bevel_core::seven::glass::Colorization::default().opaque();
    for (slug, look, era) in [
        ("vista", Look::Vista, bevel_core::aero_frame::Era::Vista),
        ("win7", Look::Seven, bevel_core::aero_frame::Era::Seven),
    ] {
        let form = ControlPanelWindow::new(look);
        let (w, h) = form.size();
        let mut fb = Framebuffer::new(w, h, 0xFF00_0000);
        let ((), recs) = bevel_core::luna::record(|| form.paint(&mut fb, theme, &fonts));
        let rec = bevel_core::luna::window_frame(recs, (w, h)).expect("the form's frame record");
        let composed = bevel_core::aero_frame::compose(&fb, &rec, era, None, None, glass);
        let path = format!("{dir}/aero-{slug}-control-panel.png");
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
