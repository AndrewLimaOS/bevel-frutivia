//! Renders the logon/welcome/lock screens of every look to PNGs for looking at
//! (lot 4, front B): `cargo run -p bevel-core --example logon_png -- /tmp/logon`
//! writes one picture per look and state at 960×540, 1×, with two sample users
//! and no account pictures (the neutral silhouette) and no pack background (the
//! code-drawn backdrop) — exactly the fallback a person without the asset pack
//! sees. Nothing here is a Microsoft asset.

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::logon::{self, Look, Screen, Shown, ShownUser, State, User};
use bevel_core::text::Fonts;
use bevel_core::theme::{BarStyle, Depth, Era, bar_theme, theme};

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/tmp/logon".to_string());
    std::fs::create_dir_all(&dir).expect("the output folder");
    let users = vec![
        User { name: "Andrew".into(), detail: String::new(), current: true },
        User { name: "Guest".into(), detail: "2 programs running".into(), current: false },
    ];
    let looks = [
        ("win95", Look::Classic(Era::Win95)),
        ("win98", Look::Classic(Era::Win98)),
        ("win2000", Look::Classic(Era::Win2000)),
        ("winxp", Look::Xp),
        ("vista", Look::Vista),
        ("win7", Look::Seven),
    ];
    let states = [
        ("choose", State::ChooseUser),
        ("welcome", State::Welcome { user: 0 }),
        ("locked", State::Locked { user: 0 }),
        ("waiting", State::Waiting { user: 1 }),
        ("logging-off", State::LoggingOff { user: 0 }),
    ];
    for (slug, look) in looks {
        let theme = match look {
            Look::Classic(era) => theme(era),
            Look::Xp => bar_theme(Era::Win2000, Depth::TrueColor, BarStyle::Xp),
            Look::Vista => bar_theme(Era::Win2000, Depth::TrueColor, BarStyle::Vista),
            Look::Seven => bar_theme(Era::Win2000, Depth::TrueColor, BarStyle::Seven),
        };
        let regular = bevel_core::text::stored(theme.font_face, theme.font_px, false)
            .unwrap_or_else(|| bevel_core::text::segoe(12, false).clone());
        let bold = bevel_core::text::stored(theme.font_face, theme.font_px, true).unwrap_or_else(|| regular.clone());
        let fonts = Fonts { regular: &regular, bold: &bold };
        for (state_slug, state) in states {
            let screen = Screen::new(look, users.clone(), state, 0);
            let layout = logon::layout(look, state, users.len(), Rect::new(0, 0, 960, 540));
            let shown = Shown {
                users: &[ShownUser { picture: None }, ShownUser { picture: None }],
                background: None,
                clock: "14:32",
                date: "Wednesday, 16 December",
            };
            let mut fb = Framebuffer::new(960, 540, 0xFF00_0000);
            logon::paint(&mut fb, theme, &fonts, &screen, &layout, &shown, 3);
            let path = format!("{dir}/logon-{slug}-{state_slug}.png");
            write_png(&path, &fb);
            println!("{path}");
        }
    }
    // Windows 2000's Ctrl+Alt+Del prompt, its own state.
    let look = Look::Classic(Era::Win2000);
    let theme = theme(Era::Win2000);
    let regular = bevel_core::text::stored(theme.font_face, theme.font_px, false).expect("Tahoma");
    let bold = bevel_core::text::stored(theme.font_face, theme.font_px, true).expect("Tahoma bold");
    let fonts = Fonts { regular: &regular, bold: &bold };
    let screen = Screen::new(look, users.clone(), State::SecureAttention, 0);
    let layout = logon::layout(look, screen.state, users.len(), Rect::new(0, 0, 960, 540));
    let shown = Shown { users: &[ShownUser { picture: None }], background: None, clock: "", date: "" };
    let mut fb = Framebuffer::new(960, 540, 0xFF00_0000);
    logon::paint(&mut fb, theme, &fonts, &screen, &layout, &shown, 0);
    let path = format!("{dir}/logon-win2000-ctrl-alt-del.png");
    write_png(&path, &fb);
    println!("{path}");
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
