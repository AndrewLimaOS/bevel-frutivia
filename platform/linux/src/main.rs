//! Bevel Frutivia on Linux, prototype v4: the classic taskbar painted by `bevel-core`
//! (the same platform-independent core the Windows bar uses), resident as a
//! real panel (EWMH strut on X11, layer-shell exclusive zone on Wayland):
//!
//!   bevel-linux --png <folder> [--era <look>|all] [--width 1280] [--scale auto|1|2]
//!       Paint the bar and its open Start menu offscreen, one PNG each per look
//!       (no display needed).
//!   bevel-linux --x11|--wayland|--backend auto|x11|wayland [--era <look>]
//!               [--scale auto|1|2] [--monitor <index|name|primary>] [--no-strut]
//!               [--seconds N] [--screenshot <file.png>]
//!       Open the bar as a resident panel along the bottom of a monitor,
//!       reserving its strip (strut on X11, exclusive zone on Wayland;
//!       --no-strut floats it), with mouse and keyboard input and real
//!       data: the Start menu lists the system's `.desktop` programs and
//!       launches them, the task buttons are the window manager's windows
//!       (EWMH on X11; Wayland's window list is a later step), the clock
//!       ticks each minute. `auto` picks Wayland when $WAYLAND_DISPLAY is
//!       set and falls back to X11 when the compositor has no layer-shell
//!       (GNOME), saying so in the log.
//!   bevel-linux --selftest <folder> [--era <look>] [--scale auto|1|2]
//!       The X11 window driven by synthetic XTest clicks (open the menu, hover,
//!       Esc, reopen, choose an entry), screenshotting each step: the input
//!       proof that runs under Xvfb with no person at the pointer.
//!
//! The generic flavors are faithful to each era, exactly as the Windows flavor
//! paints them. The Frutivia flavor (`--flavor frutivia`, or `--era frutivia`) is
//! different on purpose: Frutivia OS's own identity (aqua glass, the saturated
//! orb, a two-column menu, optional Ocean-soft sound with `--sound`) painted by
//! code in `src/frutivia.rs` over this same platform layer, replacing win4wine
//! in Frutivia OS. It never installs the generic art pack. `--lang pt` speaks
//! Portuguese (English is the default). See README.md in this folder.
//!
//! Two builds (lot 8): the default `generic` build carries every look; the
//! `frutivia-only` build (`--no-default-features --features frutivia-only`)
//! carries only the Frutivia flavor and links no bevel-art at all, so the
//! binary Frutivia OS ships embeds no generic art. The features refuse to
//! stand together, so the clean build cannot be made by accident.

#[cfg(all(feature = "generic", feature = "frutivia-only"))]
compile_error!("features `generic` and `frutivia-only` cannot stand together: build with --no-default-features --features frutivia-only for the clean Frutivia-only binary");
#[cfg(not(any(feature = "generic", feature = "frutivia-only")))]
compile_error!("build with the default `generic` feature, or --no-default-features --features frutivia-only");

mod actions;
mod apps;
mod dbus;
mod demo;
mod frutivia;
mod icons;
#[cfg(feature = "generic")]
mod era_pack;
#[cfg(feature = "generic")]
mod iso_setup;
mod shell;
mod startmenu;
mod strut;
mod tray;
mod wayland;
mod x11;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::layout::BarLayout;
use bevel_core::paint::{Bar, Menu, MenuLayout, MenuStyle};
#[cfg(feature = "generic")]
use bevel_core::paint;
use bevel_core::scale;
use bevel_core::text::Font;
#[cfg(feature = "generic")]
use bevel_core::text::Fonts as PaintFonts;
use bevel_core::theme::{self, BarStyle, Depth, Era, Theme};

/// One look a person picks, as the core names it (`theme::LOOKS`), minus Windows 3.1,
/// which has no taskbar to paint.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub slug: &'static str,
    pub era: Era,
    pub style: BarStyle,
    /// The Frutivia flavor: same platform layer and data, its own painting
    /// (`src/frutivia.rs`), never the generic art pack. Its era/style only
    /// lend the geometry (the 7 style's 40-row bar) and the data shape.
    pub frutivia: bool,
}

/// The Frutivia flavor as a look, beside the six generic ones.
pub const FRUTIVIA: Look = Look { slug: "frutivia", era: Era::Win2000, style: BarStyle::Seven, frutivia: true };

/// The looks this build carries: the six generic ones, or only Frutivia in
/// the Frutivia-only build (lot 8).
#[cfg(feature = "generic")]
pub const LOOKS: &[Look] = &[
    Look { slug: "win95", era: Era::Win95, style: BarStyle::Classic, frutivia: false },
    Look { slug: "win98", era: Era::Win98, style: BarStyle::Classic, frutivia: false },
    Look { slug: "win2000", era: Era::Win2000, style: BarStyle::Classic, frutivia: false },
    Look { slug: "winxp", era: Era::Win2000, style: BarStyle::Xp, frutivia: false },
    Look { slug: "vista", era: Era::Win2000, style: BarStyle::Vista, frutivia: false },
    Look { slug: "win7", era: Era::Win2000, style: BarStyle::Seven, frutivia: false },
];
#[cfg(not(feature = "generic"))]
pub const LOOKS: &[Look] = &[FRUTIVIA];

impl Look {
    pub fn theme(self) -> &'static Theme {
        theme::bar_theme(self.era, Depth::TrueColor, self.style)
    }
    pub fn title(self) -> &'static str {
        if self.frutivia {
            "Frutivia"
        } else {
            #[cfg(feature = "generic")]
            {
                theme::look_title(self.era, self.style)
            }
            #[cfg(not(feature = "generic"))]
            {
                self.slug
            }
        }
    }
    fn by_slug(slug: &str) -> Option<Look> {
        // The spellings a person is likely to type, beside the slug itself.
        #[cfg(feature = "generic")]
        let slug = match slug {
            "95" => "win95",
            "98" => "win98",
            "2000" => "win2000",
            "xp" => "winxp",
            "7" => "win7",
            other => other,
        };
        if slug == "frutivia" {
            return Some(FRUTIVIA);
        }
        LOOKS.iter().copied().find(|look| look.slug == slug)
    }
}

/// The letters a look draws with, regular and bold. The Frutivia flavor has
/// its own (`frutivia::letters`, lot 8) in both builds; a generic look uses
/// the core's stored letters, the same source the Windows side uses
/// (`bevel_winkit::font::letters`), so no system font is ever asked for.
fn fonts_of(look: Look) -> (Font, Font) {
    if look.frutivia {
        return frutivia::letters();
    }
    #[cfg(feature = "generic")]
    {
        let theme = look.theme();
        let letters = |bold: bool| {
            bevel_core::text::stored(theme.font_face, theme.font_px, bold)
                .or_else(|| bevel_core::text::stored("MS Sans Serif", 11, bold))
                .expect("the stored MS Sans Serif letters (proved by the core's tests)")
                .with_period_glyphs()
        };
        (letters(false), letters(true))
    }
    #[cfg(not(feature = "generic"))]
    {
        frutivia::letters()
    }
}

/// The picture that stands in for a window or program with no icon of its
/// own: the flavor's code-drawn folder, or the generic look's own picture.
pub fn fallback_icon(look: Look, size: i32) -> bevel_core::fb::Icon {
    if look.frutivia {
        return frutivia::generic_icon(size);
    }
    #[cfg(feature = "generic")]
    {
        // The era pack first (Athrio, 2026-12-21): the era's own default
        // application picture from the person's ISO, when its pack stands.
        let era = bevel_core::era_assets::PackEra::of(look.era, look.style);
        if let Some(icon) = era_pack::picture(era, bevel_core::era_assets::ALT_TAB_ICON) {
            return icon;
        }
        use bevel_core::window_icons::ClassicWindow;
        match look.style {
            BarStyle::Classic => bevel_core::icons::tree_group(look.era),
            BarStyle::Xp => bevel_core::style_pictures::xp_window(ClassicWindow::Folder, size),
            _ => bevel_core::style_pictures::seven_window(ClassicWindow::Folder, size),
        }
    }
    #[cfg(not(feature = "generic"))]
    {
        frutivia::generic_icon(size)
    }
}

/// Paints one look's bar at 1x, `width` pixels wide, with the demo data, then enlarges
/// it by the whole-number `scale` the way the Windows bar enlarges its 1x painting
/// (nearest pixels: whole sizes stay pixel-exact).
pub fn render_bar(look: Look, width: i32, scale_factor: i32, apps: &[apps::DesktopApp], tray_items: &[tray::TrayItem]) -> Framebuffer {
    let mut bar = demo::bar(look);
    // The 7 style's pinned slots are the first real programs, as live.
    if look.style == BarStyle::Seven && !apps.is_empty() {
        bar.pinned = apps
            .iter()
            .take(3)
            .map(|app| bevel_core::paint::Pinned {
                icon: icons::program_icon(app.icon.as_deref(), 32, true),
                task: None,
            })
            .collect();
    }
    tray::apply(&mut bar, look, tray_items, false, true);
    render_bar_state(look, width, scale_factor, &bar).0
}

/// Paints `bar` (the caller's live state: Start pressed while its menu is open,
/// the pointer part under the mouse, the active task) and returns the picture
/// enlarged by `scale_factor` with the 1x layout `paint_bar` computed, which is
/// what input hit-tests against (`shell::hit_bar`).
pub fn render_bar_state(look: Look, width: i32, scale_factor: i32, bar: &Bar) -> (Framebuffer, BarLayout) {
    if look.frutivia {
        let (regular, bold) = fonts_of(look);
        let (fb, layout) = frutivia::paint_bar(width, bar, &regular, &bold);
        let fb = if scale_factor > 1 { scale::upscale(&fb, scale_factor) } else { fb };
        return (fb, layout);
    }
    #[cfg(feature = "generic")]
    {
        let theme = look.theme();
        let (regular, bold) = fonts_of(look);
        let fonts = PaintFonts { regular: &regular, bold: &bold };
        let mut fb = Framebuffer::new(width, theme.bar.height, 0xFF00_0000);
        let layout = paint::paint_bar(&mut fb, theme, &fonts, bar);
        let fb = if scale_factor > 1 { scale::upscale(&fb, scale_factor) } else { fb };
        (fb, layout)
    }
    #[cfg(not(feature = "generic"))]
    {
        unreachable!("the Frutivia-only build carries no generic look")
    }
}

/// A look's Start menu, laid out and painted: the menu data (its hover is the
/// caller's to move), its style, the 1x layout input hit-tests against
/// (`MenuLayout::hit`), and the picture enlarged by the whole-number scale, as
/// the Windows flavor enlarges every menu but the 7 style's at native DPI (the
/// prototype enlarges that one too; native-DPI painting is fidelity work).
pub struct MenuRender {
    pub menu: Menu,
    pub style: MenuStyle,
    pub layout: MenuLayout,
    pub fb: Framebuffer,
    /// What choosing each entry does, one per entry (`startmenu`).
    pub actions: Vec<startmenu::MenuAction>,
}

/// Lays out and paints the Start menu for `look` (the real programs in it) in
/// a room `room` 1x pixels high (the screen above the bar), with `hover`
/// highlighted.
pub fn render_menu(
    look: Look,
    apps: &[apps::DesktopApp],
    room: i32,
    hover: Option<usize>,
    scale_factor: i32,
) -> MenuRender {
    let (regular, bold) = fonts_of(look);
    if look.frutivia {
        return frutivia::render_menu(apps, room, hover, scale_factor, &regular, &bold);
    }
    #[cfg(feature = "generic")]
    {
        let theme = look.theme();
        let fonts = PaintFonts { regular: &regular, bold: &bold };
        let (mut menu, style, actions) = startmenu::root_menu(look, apps, room);
        menu.hover = hover;
        // The same layout entry point the Windows bar opens menus through: XP's and
        // 7's menus lay themselves out, the classic ones follow their era's rule for
        // a menu longer than the screen (95 columns, 98 scrolling, 2000 columns).
        let long = bevel_core::start::long_rule(look.era, bevel_core::start::LongKind::Other, false);
        let screen = Rect::new(0, 0, 4096, room * scale_factor);
        let layout = bevel_core::start::layout_root(
            theme,
            &fonts,
            look.era,
            &menu,
            style,
            long,
            0,
            scale::Scale::whole(scale_factor),
            screen,
        );
        let mut fb = Framebuffer::new(layout.width, layout.height, 0xFF00_0000);
        paint::paint_menu(&mut fb, theme, &fonts, &menu, style, &layout);
        let fb = if scale_factor > 1 { scale::upscale(&fb, scale_factor) } else { fb };
        MenuRender { menu, style, layout, fb, actions }
    }
    #[cfg(not(feature = "generic"))]
    {
        unreachable!("the Frutivia-only build carries no generic look")
    }
}

/// Lays out, places and paints the Programs / All Programs cascade for
/// `look`, opened from `entry` of the menu standing at `parent` (both in
/// screen pixels, on `screen`), through the core's own cascade placement
/// (`start::place_cascade`, the same the Windows bar opens submenus with).
/// Returns the render and where its window stands on the screen.
pub fn render_cascade(
    look: Look,
    apps: &[apps::DesktopApp],
    screen: Rect,
    parent: Rect,
    entry: Rect,
    hover: Option<usize>,
    scale_factor: i32,
) -> (MenuRender, i32, i32) {
    let (regular, bold) = fonts_of(look);
    if look.frutivia {
        return frutivia::render_cascade(apps, screen, parent, entry, hover, scale_factor, &regular, &bold);
    }
    #[cfg(feature = "generic")]
    {
        let theme = look.theme();
        let fonts = PaintFonts { regular: &regular, bold: &bold };
        let (mut menu, style, actions) = startmenu::programs_menu(look, apps);
        menu.hover = hover;
        let long = bevel_core::start::long_rule(look.era, bevel_core::start::LongKind::Programs, false);
        let (layout, x, y) = bevel_core::start::place_cascade(
            theme,
            &fonts,
            look.era,
            &menu,
            style,
            long,
            0,
            scale::Scale::whole(scale_factor),
            screen,
            parent,
            entry,
            false,
        );
        let mut fb = Framebuffer::new(layout.width, layout.height, 0xFF00_0000);
        paint::paint_menu(&mut fb, theme, &fonts, &menu, style, &layout);
        let fb = if scale_factor > 1 { scale::upscale(&fb, scale_factor) } else { fb };
        (MenuRender { menu, style, layout, fb, actions }, x, y)
    }
    #[cfg(not(feature = "generic"))]
    {
        unreachable!("the Frutivia-only build carries no generic look")
    }
}

/// The bar's right-click menu (Athrio, 2026-12-21): Add ISOs at any time in
/// the generic flavors, painted as the era's popup menu. The Frutivia flavor
/// never asks for ISOs: `None`, and right-click does nothing there.
pub fn render_context_menu(look: Look, hover: Option<usize>, scale_factor: i32) -> Option<MenuRender> {
    if look.frutivia {
        return None;
    }
    #[cfg(feature = "generic")]
    {
        let (regular, bold) = fonts_of(look);
        let theme = look.theme();
        let fonts = PaintFonts { regular: &regular, bold: &bold };
        let (mut menu, actions) = startmenu::context_menu();
        menu.hover = hover;
        let layout = bevel_core::paint::layout_menu(theme, &fonts, &menu, MenuStyle::Popup, 600);
        let mut fb = Framebuffer::new(layout.width, layout.height, 0xFF00_0000);
        paint::paint_menu(&mut fb, theme, &fonts, &menu, MenuStyle::Popup, &layout);
        let fb = if scale_factor > 1 { scale::upscale(&fb, scale_factor) } else { fb };
        Some(MenuRender { menu, style: MenuStyle::Popup, layout, fb, actions })
    }
    #[cfg(not(feature = "generic"))]
    {
        let _ = (hover, scale_factor);
        None
    }
}

/// Whether an era pack was built since the last asking (the bar's tick):
/// generic flavors only; the Frutivia flavor never asks for ISOs.
pub fn pack_changed() -> bool {
    #[cfg(feature = "generic")]
    {
        era_pack::changed()
    }
    #[cfg(not(feature = "generic"))]
    {
        false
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
#[cfg(feature = "generic")]
pub fn install_art() -> Result<String, String> {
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
    backend: Backend,
    monitor: Option<String>,
    no_strut: bool,
    lang: Option<String>,
    sound: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Backend {
    Auto,
    X11,
    Wayland,
}

enum Mode {
    Png(PathBuf),
    /// The resident bar; the backend picks X11 or Wayland.
    Bar,
    Selftest(PathBuf),
    /// The selftest's fake StatusNotifier item (see `tray::fake_item`).
    FakeTrayItem(PathBuf, bool),
    /// The first-run ISO request (lot 12, generic flavor only).
    SetupIsos,
    /// A plain X11 window with a title and an icon, for the selftest to
    /// launch from the menu and find on the bar (no xterm/xclock is assumed
    /// to exist on the machine running the proof).
    TestWindow(String),
}

fn parse_args() -> Result<Options, String> {
    let mut options = Options {
        mode: Mode::Png(PathBuf::from(".")),
        era: None,
        width: 1280,
        // 0 = auto: 1x on ordinary screens, 2x only on very dense ones
        // (`auto_scale`). The old default of 2 made the bar giant and the
        // menu unadapted on 768p/1080p (Athrio's 2026-12-17 report).
        scale: 0,
        seconds: 0,
        screenshot: None,
        backend: Backend::Auto,
        monitor: None,
        no_strut: false,
        lang: None,
        sound: false,
    };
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
                options.mode = Mode::Bar;
                options.backend = Backend::X11;
                mode_chosen = true;
            }
            "--wayland" => {
                options.mode = Mode::Bar;
                options.backend = Backend::Wayland;
                mode_chosen = true;
            }
            "--backend" => {
                let word = value("--backend")?;
                options.backend = match word.as_str() {
                    "auto" => Backend::Auto,
                    "x11" => Backend::X11,
                    "wayland" => Backend::Wayland,
                    other => return Err(format!("unknown backend {other:?} (auto, x11, wayland)\n{}", usage())),
                };
                options.mode = Mode::Bar;
                mode_chosen = true;
            }
            "--monitor" => options.monitor = Some(value("--monitor")?),
            "--flavor" => {
                let word = value("--flavor")?;
                options.era = Some(match word.as_str() {
                    "frutivia" => FRUTIVIA,
                    #[cfg(feature = "generic")]
                    "generic" => LOOKS[0],
                    other => return Err(format!("unknown flavor {other:?} ({})\n{}", flavor_names(), usage())),
                });
            }
            "--lang" => options.lang = Some(value("--lang")?),
            "--sound" => options.sound = true,
            "--no-sound" => options.sound = false,
            "--no-strut" => options.no_strut = true,
            "--setup-isos" => {
                options.mode = Mode::SetupIsos;
                mode_chosen = true;
            }
            "--selftest" => {
                options.mode = Mode::Selftest(PathBuf::from(value("--selftest")?));
                mode_chosen = true;
            }
            "--fake-tray-item" => {
                options.mode = Mode::FakeTrayItem(PathBuf::from(value("--fake-tray-item")?), false);
                mode_chosen = true;
            }
            "--own-watcher" => {
                if let Mode::FakeTrayItem(_, own) = &mut options.mode {
                    *own = true;
                }
            }
            "--test-window" => {
                options.mode = Mode::TestWindow(value("--test-window")?);
                mode_chosen = true;
            }
            "--era" => {
                let word = value("--era")?;
                options.era = if word == "all" {
                    None
                } else {
                    Some(Look::by_slug(&word).ok_or_else(|| format!("unknown era {word:?} ({})", era_names()))?)
                };
            }
            "--width" => options.width = value("--width")?.parse().map_err(|_| "--width needs a whole number".to_string())?,
            "--scale" => {
                let word = value("--scale")?;
                options.scale = if word == "auto" {
                    0
                } else {
                    word.parse().map_err(|_| "--scale needs a whole number or auto".to_string())?
                };
            }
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
    if options.width < 320 || !(0..=4).contains(&options.scale) {
        return Err("--width must be at least 320 and --scale auto or between 1 and 4".into());
    }
    Ok(options)
}

fn flavor_names() -> &'static str {
    if cfg!(feature = "generic") { "generic, frutivia" } else { "frutivia" }
}

fn era_names() -> &'static str {
    if cfg!(feature = "generic") {
        "win95, win98, win2000, xp, vista, 7, frutivia, all"
    } else {
        "frutivia, all"
    }
}

fn usage() -> String {
    if cfg!(feature = "generic") {
        "usage:\n  bevel-linux --png <folder> [--era win95|win98|win2000|xp|vista|7|frutivia|all] [--width 1280] [--scale auto|1|2] [--lang en|pt|panromana|pangermanika|pansinika]\n  bevel-linux --x11|--wayland|--backend auto|x11|wayland [--era <look>|--flavor generic|frutivia] [--scale auto|1|2] [--monitor <index|name|primary>] [--no-strut] [--lang <lang>] [--sound|--no-sound] [--seconds N] [--screenshot <file.png>]\n  bevel-linux --selftest <folder> [--era <look>] [--scale auto|1|2]\n  bevel-linux --setup-isos   ask for your Windows ISOs and build the era packs locally"
            .into()
    } else {
        "usage:\n  bevel-linux --png <folder> [--era frutivia|all] [--width 1280] [--scale auto|1|2] [--lang en|pt|panromana|pangermanika|pansinika]\n  bevel-linux --x11|--wayland|--backend auto|x11|wayland [--flavor frutivia] [--scale auto|1|2] [--monitor <index|name|primary>] [--no-strut] [--lang <lang>] [--sound|--no-sound] [--seconds N] [--screenshot <file.png>]\n  bevel-linux --selftest <folder> [--scale auto|1|2]"
            .into()
    }
}

/// The automatic whole-number scale for a screen: 1x up to 2560x1440
/// class displays, 2x only when the panel is dense enough that a 1x bar
/// would be physically tiny (4K and up). Resolution is the honest signal
/// available on both X11 and Wayland here; `--scale N` always overrides.
pub fn auto_scale(screen_w: i32, screen_h: i32) -> i32 {
    if screen_w >= 3200 || screen_h >= 1800 {
        2
    } else {
        1
    }
}

/// Resolves the `--scale` option (0 = auto) against a screen size.
pub fn resolve_scale(scale: i32, screen_w: i32, screen_h: i32) -> i32 {
    if scale == 0 {
        auto_scale(screen_w, screen_h)
    } else {
        scale
    }
}

/// The system's real programs, said out loud so a run's log shows what the
/// menu will list.
fn load_apps(extra: &[PathBuf]) -> Vec<apps::DesktopApp> {
    let apps = apps::load(extra);
    let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
    println!("{} real programs from .desktop files: {}", apps.len(), names.join(", "));
    apps
}

/// The selftest's own program: a `.desktop` file in a scratch folder whose
/// `Exec` is this very binary's `--test-window`, so choosing it in the menu
/// launches a real process with a real window, through the same parsing and
/// launching path as any system program. Returns the folder to search first.
fn selftest_apps_dir(folder: &Path) -> Result<PathBuf, String> {
    let dir = folder.join("selftest-applications");
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
    let exe = std::env::current_exe().map_err(|e| format!("cannot find this program's path: {e}"))?;
    let text = format!(
        "[Desktop Entry]\nName=Bevel Test Window\nExec=\"{}\" --test-window \"Bevel Test Window\"\nIcon=bevel-test-window\nTerminal=false\nType=Application\nCategories=Utility;\n",
        exe.display()
    );
    let path = dir.join("bevel-test-window.desktop");
    std::fs::write(&path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(dir)
}

fn run() -> Result<(), String> {
    let mut options = parse_args()?;
    if matches!(options.mode, Mode::Png(_)) && options.scale == 0 {
        options.scale = 1;
    }
    if let Mode::TestWindow(title) = &options.mode {
        return x11::test_window(title);
    }
    if let Mode::FakeTrayItem(log, own_watcher) = &options.mode {
        return tray::fake_item(log, *own_watcher);
    }
    if let Mode::SetupIsos = &options.mode {
        #[cfg(feature = "generic")]
        return iso_setup::run();
        #[cfg(not(feature = "generic"))]
        return Err("the Frutivia flavor never asks for ISOs; it has its own identity".into());
    }
    let lang = frutivia::Lang::detect(options.lang.as_deref());
    frutivia::set_lang(lang);
    frutivia::set_sound(options.sound);
    if options.sound {
        println!("sound: Ocean-soft interface sound on (--no-sound turns it off)");
    }
    // The Frutivia flavor never installs the generic art pack: its painting
    // is code in src/frutivia.rs, so a Frutivia ISO carries no Microsoft
    // art. Generic looks still need the pack, as before.
    let flavor_frutivia = options.era.is_some_and(|look| look.frutivia);
    if flavor_frutivia || cfg!(not(feature = "generic")) {
        println!("flavor: Frutivia (own painting, generic art pack not installed; language {})", lang.slug());
    } else {
        #[cfg(feature = "generic")]
        println!("{}", install_art()?);
    }
    match &options.mode {
        Mode::Png(folder) => {
            std::fs::create_dir_all(folder).map_err(|e| format!("cannot make {}: {e}", folder.display()))?;
            let apps = load_apps(&[]);
            // The real tray, given a moment to settle: with an item standing
            // the pictures show it in place of the demo tray.
            let mut tray = tray::Tray::new();
            let settle = std::time::Instant::now();
            while settle.elapsed() < std::time::Duration::from_millis(1500) {
                tray.poll();
                if tray.items().iter().any(|i| !i.title.is_empty()) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            println!(
                "tray: {} item(s) on the session bus{}",
                tray.items().len(),
                if tray.items().is_empty() { " (demo tray in the pictures)" } else { "" }
            );
            let looks: Vec<Look> = options.era.map_or_else(|| LOOKS.to_vec(), |look| vec![look]);
            // The width asked for is the picture's; the bar is painted at 1x and enlarged.
            let paint_width = options.width / options.scale;
            for look in looks {
                let fb = render_bar(look, paint_width, options.scale, &apps, tray.items());
                let path = folder.join(if look.frutivia {
                    format!("frutivia-bar-{}x{}.png", fb.width, fb.height)
                } else {
                    format!("bevel-linux-{}-{}x{}.png", look.slug, fb.width, fb.height)
                });
                write_png(&fb, &path)?;
                println!("{} ({}): {}x{} -> {}", look.title(), look.slug, fb.width, fb.height, path.display());
                // The open Start menu with the real programs in it, its first
                // selectable entry highlighted, in the room a 720-row screen
                // leaves above the bar; then its Programs cascade beside it.
                let room = 720 / options.scale - look.theme().bar.height;
                let probe = render_menu(look, &apps, room, None, 1);
                let hover = shell::step_hover(&probe.menu, probe.style, None, 1);
                let menu = render_menu(look, &apps, room, hover, options.scale);
                let path = folder.join(if look.frutivia {
                    "frutivia-menu.png".to_string()
                } else {
                    format!("menu-{}.png", look.slug)
                });
                write_png(&menu.fb, &path)?;
                println!("{} Start menu: {}x{} -> {}", look.title(), menu.fb.width, menu.fb.height, path.display());
                if let Some(entry) = menu.actions.iter().position(|a| *a == startmenu::MenuAction::Programs) {
                    let screen = Rect::new(0, 0, options.width, 720);
                    let parent = Rect::new(0, 720 - look.theme().bar.height * options.scale - menu.fb.height, menu.fb.width, menu.fb.height);
                    let r = menu.layout.rects[entry];
                    let entry_rect = Rect::new(
                        parent.x + r.x * options.scale,
                        parent.y + r.y * options.scale,
                        r.w * options.scale,
                        r.h * options.scale,
                    );
                    let (cascade, _, _) = render_cascade(look, &apps, screen, parent, entry_rect, Some(0), options.scale);
                    let path = folder.join(if look.frutivia {
                        "frutivia-menu-programs.png".to_string()
                    } else {
                        format!("menu-{}-programs.png", look.slug)
                    });
                    write_png(&cascade.fb, &path)?;
                    println!(
                        "{} Programs cascade ({} programs): {}x{} -> {}",
                        look.title(),
                        apps.len(),
                        cascade.fb.width,
                        cascade.fb.height,
                        path.display()
                    );
                }
            }
            Ok(())
        }
        Mode::Bar => {
            #[cfg(feature = "generic")]
            if !flavor_frutivia && iso_setup::request_stands() {
                println!("first run: no era pack yet — run `bevel-linux --setup-isos` to bring your Windows ISOs (faithful eras), or keep going in the reduced mode");
            }
            let look = options.era.unwrap_or(LOOKS[0]);
            let apps = load_apps(&[]);
            let monitor = options.monitor.as_deref();
            let run_x11 = |apps: Vec<apps::DesktopApp>| {
                println!("backend: X11 (EWMH strut panel)");
                x11::run(look, options.scale, options.seconds, options.screenshot.as_deref(), None, apps, monitor, options.no_strut)
            };
            match options.backend {
                Backend::X11 => run_x11(apps),
                Backend::Wayland => {
                    println!("backend: Wayland (layer-shell panel)");
                    if options.screenshot.is_some() {
                        println!("note: --screenshot reads the X11 root window; on Wayland use grim or the compositor's own capture");
                    }
                    wayland::run(look, options.scale, options.seconds, apps, monitor, options.no_strut)
                        .map_err(|e| e.strip_prefix(wayland::NO_LAYER_SHELL).map(str::to_string).unwrap_or(e))
                }
                Backend::Auto => {
                    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                        println!("backend: auto -> Wayland ($WAYLAND_DISPLAY is set)");
                        match wayland::run(look, options.scale, options.seconds, apps.clone(), monitor, options.no_strut) {
                            Ok(()) => Ok(()),
                            Err(e) if e.starts_with(wayland::NO_LAYER_SHELL) => {
                                println!("backend: {}", e.strip_prefix(wayland::NO_LAYER_SHELL).unwrap_or(&e));
                                if std::env::var_os("DISPLAY").is_some() {
                                    println!("backend: falling back to X11 (XWayland), where the strut still reserves the strip");
                                    run_x11(apps)
                                } else {
                                    Err(format!(
                                        "{}; and $DISPLAY is not set, so there is no XWayland to fall back to",
                                        e.strip_prefix(wayland::NO_LAYER_SHELL).unwrap_or(&e)
                                    ))
                                }
                            }
                            Err(e) => Err(e),
                        }
                    } else {
                        println!("backend: auto -> X11 (no $WAYLAND_DISPLAY)");
                        run_x11(apps)
                    }
                }
            }
        }
        Mode::Selftest(folder) => {
            std::fs::create_dir_all(folder).map_err(|e| format!("cannot make {}: {e}", folder.display()))?;
            let look = options.era.unwrap_or(LOOKS[0]);
            let extra = selftest_apps_dir(folder)?;
            let apps = load_apps(&[extra]);
            x11::run(look, options.scale, 0, None, Some(folder), apps, options.monitor.as_deref(), options.no_strut)
        }
        Mode::TestWindow(_) | Mode::FakeTrayItem(_, _) | Mode::SetupIsos => unreachable!("handled above"),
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

#[cfg(test)]
mod scale_tests {
    use super::{auto_scale, resolve_scale};

    #[test]
    fn ordinary_screens_get_1x_dense_ones_2x() {
        assert_eq!(auto_scale(1024, 768), 1);
        assert_eq!(auto_scale(1366, 768), 1);
        assert_eq!(auto_scale(1920, 1080), 1);
        assert_eq!(auto_scale(2560, 1440), 1);
        assert_eq!(auto_scale(3840, 2160), 2);
        assert_eq!(resolve_scale(0, 1920, 1080), 1);
        assert_eq!(resolve_scale(2, 1024, 768), 2);
        assert_eq!(resolve_scale(1, 3840, 2160), 1);
    }
}
