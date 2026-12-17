//! Renders the logon/welcome/lock screens of every look to PNGs for looking at
//! (lot 4; lot 11 measured them against the media and Athrio's references):
//! `cargo run -p bevel-core --example logon_png -- /tmp/logon [pack-root]`
//! writes one picture per look and state at 1280×720. With a pack root (the
//! `assets/` folder `tools/dev/extract-era-assets.py` wrote, e.g. extracted
//! with `--only logon/`), each era's own background, branding, picture frame
//! and account pictures are loaded from it — hash-verified against its
//! manifest, as the platform loader does — so the render shows the faithful
//! screen the pack gives. Without one, the code-drawn fallback stands.
//! Windows 3.1 had no logon screen; its picture says so over its desktop.

use bevel_core::era_assets::{self, PackEra};
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::logon::{self, Look, Screen, Shown, ShownUser, State, User};
use bevel_core::text::Fonts;
use bevel_core::theme::{BarStyle, Depth, Era, bar_theme, theme};

fn pack_picture(root: Option<&str>, era: PackEra, name: &str) -> Option<Icon> {
    let root = root?;
    let dir = format!("{root}/{}", era.dir());
    let manifest = std::fs::read_to_string(format!("{dir}/manifest.txt")).ok()?;
    let (manifest, _) = era_assets::parse_manifest(&manifest);
    let file = manifest.file(name)?;
    let bytes = std::fs::read(format!("{dir}/{file}")).ok()?;
    // The loader's rule: a file whose fingerprint does not match is not used.
    let digest = bevel_core::package::sha256(&bytes);
    if manifest.sha256(name) != Some(digest) {
        return None;
    }
    let picture = era_assets::decode_bmp(&bytes)
        .or_else(|| era_assets::decode_ico(&bytes, 256))
        .or_else(|| bevel_core::jpeg::decode(&bytes))?;
    Some(Icon { width: picture.width, height: picture.height, pixels: picture.pixels })
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/tmp/logon".to_string());
    let pack = std::env::args().nth(2);
    std::fs::create_dir_all(&dir).expect("the output folder");
    let users = vec![
        User { name: "Athrio".into(), detail: "4 programs running".into(), current: true },
        User { name: "Guest".into(), detail: String::new(), current: false },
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
        let era = look.pack_era();
        let background = pack_picture(pack.as_deref(), era, logon::BACKGROUND_PICTURE);
        let branding = pack_picture(pack.as_deref(), era, logon::BRANDING_PICTURE)
            .or_else(|| pack_picture(pack.as_deref(), era, logon::LOGO_PICTURE))
            .or_else(|| pack_picture(pack.as_deref(), era, "logon/icon"));
        let frame = pack_picture(pack.as_deref(), era, logon::FRAME_PICTURE);
        // Account pictures from the pack: the era's own defaults, as a
        // person who picked them would see (XP kick/guest — Athrio's
        // pick, lot 12 — Vista/7 tiles).
        let first = ["logon/user-picture-kick", "logon/user-picture-duck", "logon/user-picture-tile-10", "logon/default-picture"]
            .iter()
            .find_map(|name| pack_picture(pack.as_deref(), era, name));
        let second = ["logon/user-picture-guest", "logon/guest-picture", "logon/user-picture-tile-11"]
            .iter()
            .find_map(|name| pack_picture(pack.as_deref(), era, name));
        for (state_slug, state) in states {
            let screen = Screen::new(look, users.clone(), state, 0);
            let layout = logon::layout(look, state, users.len(), Rect::new(0, 0, 1280, 720));
            let shown = Shown {
                users: &[ShownUser { picture: first.as_ref() }, ShownUser { picture: second.as_ref() }],
                background: background.as_ref(),
                clock: "14:32",
                date: "Thursday, 17 December",
                branding: branding.as_ref(),
                frame: frame.as_ref(),
            };
            let mut fb = Framebuffer::new(1280, 720, 0xFF00_0000);
            logon::paint(&mut fb, theme, &fonts, &screen, &layout, &shown, 3);
            let path = format!("{dir}/login-{slug}-{state_slug}.png");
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
    let layout = logon::layout(look, screen.state, users.len(), Rect::new(0, 0, 1280, 720));
    let shown = Shown {
        users: &[ShownUser { picture: None }],
        background: None,
        clock: "",
        date: "",
        branding: None,
        frame: None,
    };
    let mut fb = Framebuffer::new(1280, 720, 0xFF00_0000);
    logon::paint(&mut fb, theme, &fonts, &screen, &layout, &shown, 0);
    let path = format!("{dir}/login-win2000-ctrl-alt-del.png");
    write_png(&path, &fb);
    println!("{path}");

    // Windows 3.1 had no logon screen at all: it went straight to Program
    // Manager. The picture says exactly that over its teal desktop.
    let mut fb = Framebuffer::new(1280, 720, 0xFF00_8080);
    let note = "Windows 3.1 had no logon screen";
    let sub = "It went straight to Program Manager; there is nothing to recreate here.";
    bold.draw(&mut fb, (1280 - bold.measure(note)) / 2, 330, note, 0xFFFFFFFF);
    regular.draw(&mut fb, (1280 - regular.measure(sub)) / 2, 360, sub, 0xFFFFFFFF);
    let path = format!("{dir}/login-win31-none.png");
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
