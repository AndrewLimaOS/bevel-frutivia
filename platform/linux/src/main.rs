//! Bevel Frutivia on Linux, prototype v0: the classic taskbar painted by `bevel-core`
//! (the same platform-independent core the Windows bar uses), shown two ways:
//!
//!   bevel-linux --png <folder> [--era <look>|all] [--width 1280] [--scale 2]
//!       Paint the bar offscreen and write one PNG per look (no display needed).
//!   bevel-linux --x11 [--era <look>] [--scale 2] [--seconds N] [--screenshot <file.png>]
//!       Open the bar as an X11 dock window along the bottom of the screen.
//!
//! The looks are the generic flavors: faithful to each era, exactly as the Windows
//! flavor paints them. The Frutivia flavor (its own identity, replacing win4wine in
//! Frutivia OS) will be a theme/art pack over this same platform layer; it is not in
//! the prototype yet. See README.md in this folder.

mod demo;
mod x11;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bevel_core::fb::Framebuffer;
use bevel_core::paint;
use bevel_core::scale;
use bevel_core::text::{Font, Fonts};
use bevel_core::theme::{self, BarStyle, Depth, Era, Theme};

/// One look a person picks, as the core names it (`theme::LOOKS`), minus Windows 3.1,
/// which has no taskbar to paint.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub slug: &'static str,
    pub era: Era,
    pub style: BarStyle,
}

pub const LOOKS: [Look; 6] = [
    Look { slug: "win95", era: Era::Win95, style: BarStyle::Classic },
    Look { slug: "win98", era: Era::Win98, style: BarStyle::Classic },
    Look { slug: "win2000", era: Era::Win2000, style: BarStyle::Classic },
    Look { slug: "winxp", era: Era::Win2000, style: BarStyle::Xp },
    Look { slug: "vista", era: Era::Win2000, style: BarStyle::Vista },
    Look { slug: "win7", era: Era::Win2000, style: BarStyle::Seven },
];

impl Look {
    pub fn theme(self) -> &'static Theme {
        theme::bar_theme(self.era, Depth::TrueColor, self.style)
    }
    pub fn title(self) -> &'static str {
        theme::look_title(self.era, self.style)
    }
    fn by_slug(slug: &str) -> Option<Look> {
        // The spellings a person is likely to type, beside the slug itself.
        let slug = match slug {
            "95" => "win95",
            "98" => "win98",
            "2000" => "win2000",
            "xp" => "winxp",
            "7" => "win7",
            other => other,
        };
        LOOKS.iter().copied().find(|look| look.slug == slug)
    }
}

/// The stored letters of a theme, regular and bold: the same source the Windows side
/// uses (`bevel_winkit::font::letters`), so no system font is ever asked for.
fn fonts_of(theme: &Theme) -> (Font, Font) {
    let letters = |bold: bool| {
        bevel_core::text::stored(theme.font_face, theme.font_px, bold)
            .or_else(|| bevel_core::text::stored("MS Sans Serif", 11, bold))
            .expect("the stored MS Sans Serif letters (proved by the core's tests)")
            .with_period_glyphs()
    };
    (letters(false), letters(true))
}

/// Paints one look's bar at 1x, `width` pixels wide, with the demo data, then enlarges
/// it by the whole-number `scale` the way the Windows bar enlarges its 1x painting
/// (nearest pixels: whole sizes stay pixel-exact).
pub fn render_bar(look: Look, width: i32, scale_factor: i32) -> Framebuffer {
    let theme = look.theme();
    let (regular, bold) = fonts_of(theme);
    let fonts = Fonts { regular: &regular, bold: &bold };
    let mut fb = Framebuffer::new(width, theme.bar.height, 0xFF00_0000);
    let bar = demo::bar(look);
    paint::paint_bar(&mut fb, theme, &fonts, &bar);
    if scale_factor > 1 {
        scale::upscale(&fb, scale_factor)
    } else {
        fb
    }
}

/// Writes a framebuffer (`0xAARRGGBB` pixels) as an RGBA PNG.
pub fn write_png(fb: &Framebuffer, path: &Path) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), fb.width as u32, fb.height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| format!("{}: {e}", path.display()))?;
    let mut rgba = Vec::with_capacity(fb.pixels.len() * 4);
    for &p in &fb.pixels {
        rgba.extend_from_slice(&[((p >> 16) & 0xFF) as u8, ((p >> 8) & 0xFF) as u8, (p & 0xFF) as u8, (p >> 24) as u8]);
    }
    writer.write_image_data(&rgba).map_err(|e| format!("{}: {e}", path.display()))?;
    writer.finish().map_err(|e| format!("{}: {e}", path.display()))
}

/// Hands the core its shared art file (`bevel95.dat`), as every Bevel95 program must
/// before painting a look that draws from it (XP, Vista and 7 do; the classic looks
/// need none of it). The Windows side reads the file beside the exe; here the search
/// is `$BEVEL95_DAT`, then beside this exe, then the working folder. With no file at
/// all, the prototype builds the same bytes in memory (`art_file::build`, the one
/// place the file is made) and says so: that keeps the pictures inside this binary,
/// which a shipped Linux build must not do (it will carry the `.dat` beside it, like
/// the Windows flavor, so the generic art pack and the Frutivia art pack stay apart).
fn install_art() -> Result<String, String> {
    use bevel_core::art_file;
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(path) = std::env::var_os("BEVEL95_DAT") {
        candidates.push(PathBuf::from(path));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(folder) = exe.parent() {
            candidates.push(folder.join(art_file::FILE_NAME));
        }
    }
    candidates.push(PathBuf::from(art_file::FILE_NAME));
    for path in &candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
            let facts = art_file::install(bytes).map_err(|p| format!("{} does not fit this build: {p:?}", path.display()))?;
            return Ok(format!("art file {} ({} pictures, stamp {})", path.display(), facts.pictures, facts.stamp));
        }
    }
    let bytes: &'static [u8] = Box::leak(art_file::build("bevel-linux prototype").into_boxed_slice());
    let facts = art_file::install(bytes).map_err(|p| format!("the built-in art does not read back: {p:?}"))?;
    Ok(format!(
        "no {} found, so the prototype built the art in memory ({} pictures); a shipped build carries the file beside the program",
        art_file::FILE_NAME,
        facts.pictures
    ))
}

struct Options {
    mode: Mode,
    era: Option<Look>,
    width: i32,
    scale: i32,
    seconds: u64,
    screenshot: Option<PathBuf>,
}

enum Mode {
    Png(PathBuf),
    X11,
}

fn parse_args() -> Result<Options, String> {
    let mut options = Options { mode: Mode::Png(PathBuf::from(".")), era: None, width: 1280, scale: 2, seconds: 0, screenshot: None };
    let mut mode_chosen = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value\n{}", usage()));
        match arg.as_str() {
            "--png" => {
                options.mode = Mode::Png(PathBuf::from(value("--png")?));
                mode_chosen = true;
            }
            "--x11" => {
                options.mode = Mode::X11;
                mode_chosen = true;
            }
            "--era" => {
                let word = value("--era")?;
                options.era = if word == "all" {
                    None
                } else {
                    Some(Look::by_slug(&word).ok_or_else(|| format!("unknown era {word:?} (win95, win98, win2000, xp, vista, 7, all)"))?)
                };
            }
            "--width" => options.width = value("--width")?.parse().map_err(|_| "--width needs a whole number".to_string())?,
            "--scale" => options.scale = value("--scale")?.parse().map_err(|_| "--scale needs a whole number".to_string())?,
            "--seconds" => options.seconds = value("--seconds")?.parse().map_err(|_| "--seconds needs a whole number".to_string())?,
            "--screenshot" => options.screenshot = Some(PathBuf::from(value("--screenshot")?)),
            "--help" | "-h" => {
                println!("{}", usage());
                std::process::exit(0);
            }
            other => return Err(format!("unknown option {other:?}\n{}", usage())),
        }
    }
    if !mode_chosen {
        return Err(usage());
    }
    if options.width < 320 || !(1..=4).contains(&options.scale) {
        return Err("--width must be at least 320 and --scale between 1 and 4".into());
    }
    Ok(options)
}

fn usage() -> String {
    "usage:\n  bevel-linux --png <folder> [--era win95|win98|win2000|xp|vista|7|all] [--width 1280] [--scale 2]\n  bevel-linux --x11 [--era <look>] [--scale 2] [--seconds N] [--screenshot <file.png>]"
        .into()
}

fn run() -> Result<(), String> {
    let options = parse_args()?;
    println!("{}", install_art()?);
    match &options.mode {
        Mode::Png(folder) => {
            std::fs::create_dir_all(folder).map_err(|e| format!("cannot make {}: {e}", folder.display()))?;
            let looks: Vec<Look> = options.era.map_or_else(|| LOOKS.to_vec(), |look| vec![look]);
            // The width asked for is the picture's; the bar is painted at 1x and enlarged.
            let paint_width = options.width / options.scale;
            for look in looks {
                let fb = render_bar(look, paint_width, options.scale);
                let path = folder.join(format!("bevel-linux-{}-{}x{}.png", look.slug, fb.width, fb.height));
                write_png(&fb, &path)?;
                println!("{} ({}): {}x{} -> {}", look.title(), look.slug, fb.width, fb.height, path.display());
            }
            Ok(())
        }
        Mode::X11 => {
            let look = options.era.unwrap_or(LOOKS[0]);
            x11::run(look, options.scale, options.seconds, options.screenshot.as_deref())
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("bevel-linux: {e}");
            ExitCode::FAILURE
        }
    }
}
