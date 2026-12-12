//! Windows 7 Basic's taskbar (`bevel_core::seven`): its golden pictures (new files
//! `tests/golden/seven-*.png`, written only by the ignored `write_seven_golden`). The comparison
//! with the owner's own Windows 7 is in `seven_pc.rs` (brief 116).

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::fb::{Framebuffer, Icon};
use bevel_core::seven::menu::Hot;
use bevel_core::seven::{self, Orb, Press, SevenBar, Slot, SlotKind};
use bevel_core::text::{self, Font};

/// Windows 7's own letters at 100% (brief 120): Segoe UI with ClearType.
fn clock_font() -> Font {
    text::segoe(12, false).clone()
}

fn read_png(path: &Path) -> Framebuffer {
    let file = BufReader::new(File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => panic!("{}: {other:?}", path.display()),
    };
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    let pixels = buf[..info.line_size * info.height as usize]
        .chunks(step)
        .map(|c| 0xFF00_0000 | (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]))
        .collect();
    Framebuffer { width: info.width as i32, height: info.height as i32, pixels }
}

fn write_png(path: &Path, fb: &Framebuffer) {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, fb.width as u32, fb.height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let data: Vec<u8> = fb.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect();
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

// ---- test pictures (made up here, not Windows'): plain shapes standing in for program icons ----

/// A 32x32 stand-in for a program's picture: a colored square with a darker edge and corners
/// left see-through.
fn program_icon(color: u32) -> Icon {
    let dark = 0xFF00_0000 | ((color & 0xFE_FEFE) >> 1);
    let pixels = (0..32 * 32)
        .map(|i| {
            let (x, y) = (i % 32, i / 32);
            let edge = x == 2 || y == 2 || x == 29 || y == 29;
            let inside = (2..=29).contains(&x) && (2..=29).contains(&y);
            if !inside || ((x == 2 || x == 29) && (y == 2 || y == 29)) {
                0
            } else if edge {
                dark
            } else {
                0xFF00_0000 | color
            }
        })
        .collect();
    Icon { width: 32, height: 32, pixels }
}

/// `program_icon` drawn at `side` square (the scale's own size, not enlarged): the same shape, its
/// edge one pixel at every size.
fn program_icon_at(color: u32, side: i32) -> Icon {
    let dark = 0xFF00_0000 | ((color & 0xFE_FEFE) >> 1);
    let (a, b) = (side / 16, side - 1 - side / 16);
    let pixels = (0..side * side)
        .map(|i| {
            let (x, y) = (i % side, i / side);
            let inside = (a..=b).contains(&x) && (a..=b).contains(&y);
            if !inside || ((x == a || x == b) && (y == a || y == b)) {
                0
            } else if x == a || y == a || x == b || y == b {
                dark
            } else {
                0xFF00_0000 | color
            }
        })
        .collect();
    Icon { width: side, height: side, pixels }
}

/// A 16x16 stand-in for a notification icon.
fn tray_icon(color: u32) -> Icon {
    let pixels = (0..16 * 16)
        .map(|i| {
            let (x, y) = (i % 16, i / 16);
            if (2..14).contains(&x) && (3..13).contains(&y) { 0xFF00_0000 | color } else { 0 }
        })
        .collect();
    Icon { width: 16, height: 16, pixels }
}

const BLUE: u32 = 0x2D6FD0;
const YELLOW: u32 = 0xE8C040;
const ORANGE: u32 = 0xE87020;
const GREEN: u32 = 0x40A040;
const GRAY: u32 = 0x909090;

fn pinned_three() -> Vec<Slot> {
    vec![
        Slot::new(SlotKind::Pinned, Some(program_icon(BLUE))),
        Slot::new(SlotKind::Pinned, Some(program_icon(YELLOW))),
        Slot::new(SlotKind::Pinned, Some(program_icon(ORANGE))),
    ]
}

/// A slot of `kind` in a state (brief 116's states, from the owner's Windows 7).
fn state(kind: SlotKind, color: u32, windows: usize, hot: bool, pressed: bool, flashing: bool) -> Slot {
    Slot { windows, hot, pressed, flashing, ..Slot::new(kind, Some(program_icon(color))) }
}

fn draw(bar: &SevenBar, width: i32) -> Framebuffer {
    let l = seven::layout(width, bar.slots.len(), bar.tray_icons.len(), bar.clock_space);
    let mut fb = Framebuffer::new(width, seven::HEIGHT, 0xFF00_0000);
    seven::paint(&mut fb, bar, &l, &clock_font());
    fb
}

/// The golden scenes: the bar 1024 wide.
fn scenes() -> Vec<(&'static str, Framebuffer)> {
    let font = clock_font();
    let clock = |time: &str, date: &str, icons: Vec<Icon>| SevenBar {
        orb: Orb::Normal,
        slots: Vec::new(),
        tray_icons: icons,
        arrow: Press::Normal,
        arrow_open: false,
        show_desktop: Press::Normal,
        pages: Press::Normal,
        tray_boxes: Vec::new(),
        clock_box: Press::Normal,
        language: String::new(),
        language_box: Press::Normal,
        time: time.into(),
        date: date.into(),
        clock_space: seven::clock_space_for(&font, time, date),
        glass: None,
    };
    // 1: empty, the three programs Windows pins
    let mut empty = clock("10:05 AM", "11/25/2026", vec![tray_icon(GRAY), tray_icon(GREEN)]);
    empty.slots = pinned_three();
    // 2: two running and one in front (the second pinned program is in front)
    let mut busy = clock("10:05 AM", "11/25/2026", vec![tray_icon(GRAY), tray_icon(GREEN)]);
    busy.slots = pinned_three();
    busy.slots[0].kind = SlotKind::Running;
    busy.slots[1].kind = SlotKind::Front;
    busy.slots.push(Slot::new(SlotKind::Running, Some(program_icon(GREEN))));
    // 3: a wide notification area (seven icons) and the Start menu open
    let icons = [GRAY, GREEN, BLUE, ORANGE, YELLOW, GRAY, GREEN].iter().map(|&c| tray_icon(c)).collect();
    let mut wide = clock("12:59 PM", "12/31/2026", icons);
    wide.slots = pinned_three();
    wide.orb = Orb::MenuOpen;
    // 4 (brief 116): every slot state: pinned under the pointer and pressed, running under the
    // pointer and pressed, in front under the pointer and pressed, flashing, stacks of two and three
    // windows (running and in front); the orb under the pointer.
    let mut states = clock("10:05 AM", "11/25/2026", vec![tray_icon(GRAY), tray_icon(GREEN)]);
    states.orb = Orb::Hot;
    states.slots = vec![
        state(SlotKind::Pinned, BLUE, 1, true, false, false),
        state(SlotKind::Pinned, YELLOW, 1, true, true, false),
        state(SlotKind::Running, ORANGE, 1, true, false, false),
        state(SlotKind::Running, GREEN, 1, true, true, false),
        state(SlotKind::Front, BLUE, 1, true, false, false),
        state(SlotKind::Front, YELLOW, 1, true, true, false),
        state(SlotKind::Running, ORANGE, 1, false, false, true),
        state(SlotKind::Running, GREEN, 2, false, false, false),
        state(SlotKind::Running, BLUE, 3, false, false, false),
        state(SlotKind::Front, YELLOW, 2, false, false, false),
        state(SlotKind::Front, ORANGE, 3, false, false, false),
    ];
    // 5: Show desktop under the pointer, the hidden-icons arrow pressed, the orb pressed.
    let mut buttons = clock("10:05 AM", "11/25/2026", vec![tray_icon(GRAY), tray_icon(GREEN)]);
    buttons.slots = pinned_three();
    buttons.orb = Orb::Pressed;
    buttons.show_desktop = Press::Hot;
    buttons.arrow = Press::Pressed;
    // 6 (brief 116): a full bar: 14 programs narrowed to share the room; a page of 15 with the
    // page arrows under the pointer.
    let colors = [BLUE, GREEN, ORANGE, YELLOW, GRAY];
    let many = |n: usize| -> Vec<Slot> {
        (0..n).map(|i| Slot::new(if i == 4 { SlotKind::Front } else { SlotKind::Running }, Some(program_icon(colors[i % 5])))).collect()
    };
    let mut narrow = clock("10:05 AM", "11/25/2026", vec![tray_icon(GRAY), tray_icon(GREEN)]);
    narrow.slots = many(14);
    let mut paged = clock("10:05 AM", "11/25/2026", vec![tray_icon(GRAY), tray_icon(GREEN)]);
    paged.slots = many(15);
    paged.pages = Press::Hot;
    let paged_fb = {
        let l = seven::layout_paged(1024, 15, 2, paged.clock_space);
        let mut fb = Framebuffer::new(1024, seven::HEIGHT, 0xFF00_0000);
        seven::paint(&mut fb, &paged, &l, &clock_font());
        fb
    };
    // 7 (brief 116, step 5): the bar at 125%, 150% and 200%: pinned, running, in front, under
    // the pointer, a stack; the orb under the pointer.
    let at = |dpi: seven::Dpi, thick: bool| {
        let mut b = clock("10:05 AM", "11/25/2026", vec![tray_icon(GRAY), tray_icon(GREEN)]);
        // The clock's letters at the scale (brief 118: drawn anew, the stand-in Tahoma).
        let letters = dpi.letters(false);
        b.clock_space = seven::clock_space_for(letters, "10:05 AM", "11/25/2026");
        b.orb = Orb::Hot;
        b.slots = vec![
            state(SlotKind::Pinned, BLUE, 1, false, false, false),
            state(SlotKind::Running, GREEN, 1, false, false, false),
            state(SlotKind::Front, ORANGE, 1, false, false, false),
            state(SlotKind::Running, YELLOW, 1, true, false, false),
            state(SlotKind::Running, BLUE, 3, false, false, false),
        ];
        let mut l = seven::layout_at(dpi, 1024, b.slots.len(), 2, b.clock_space);
        l.thick = seven::thick_lines(dpi, thick);
        let mut fb = Framebuffer::new(1024, l.height, 0xFF00_0000);
        seven::paint(&mut fb, &b, &l, letters);
        fb
    };
    // 8 (brief 119): the Start menu laid out and drawn at 150% and 175% on a 1024x768 screen above
    // the bar at that scale: made-up programs (pictures of the scale's size), the user "User"; at
    // 150% a program under the pointer, at 175% (shortened as Windows 7 shortened it on that screen:
    // fewer programs, no user tile) a right-column entry under the pointer.
    // (brief 120: `thick` Bevel95's own thicker lines; `list` All Programs opened in place)
    let menu_at = |dpi: seven::Dpi, hot: Hot, thick: bool, list: bool| {
        use seven::menu::{self as sm, ProgramRow, RightEntry, SevenMenu};
        let item = |s: &str| RightEntry::Item(s.into());
        let right = vec![
            item("Documents"),
            item("Pictures"),
            item("Music"),
            RightEntry::Separator,
            item("Computer"),
            RightEntry::Separator,
            item("Control Panel"),
            item("Devices and Printers"),
            item("Default Programs"),
            item("Help and Support"),
        ];
        let names = ["Notes", "Calculator", "Paint", "Mail", "Pictures Viewer", "Games", "Address Book", "Sound Recorder", "Remote Desktop", "Magnifier"];
        let room = 768 - dpi.height();
        let (height, p, r, tile) = sm::fit(dpi, names.len(), &right, room);
        let side = dpi.icon();
        let menu = SevenMenu {
            programs: names[..p]
                .iter()
                .enumerate()
                .map(|(k, n)| ProgramRow { name: (*n).into(), icon: Some(program_icon_at(colors[k % 5], side)), submenu: k == 1 })
                .collect(),
            user: "User".into(),
            right: sm::trimmed(&right, r),
            hot: Some(hot),
            height,
            dpi,
            tile,
            thick,
            ..SevenMenu::default()
        };
        let mut menu = menu;
        if list {
            let row = |n: &str, depth: i32, folder: bool| sm::ListRow { name: n.into(), icon: Some(program_icon_at(colors[n.len() % 5], 4 * dpi.quarters())), depth, folder, path: Vec::new(), item: None };
            let mut rows: Vec<sm::ListRow> = names.iter().map(|n| row(n, 0, false)).collect();
            rows.push(row("Accessories", 0, true));
            rows.extend(["Notepad", "Run", "Snipping Tool", "Sync Center", "WordPad"].map(|n| row(n, 1, false)));
            rows.extend(["System Tools", "Tablet PC"].map(|n| row(n, 1, true)));
            rows.extend(["Games", "Maintenance", "Startup"].map(|n| row(n, 0, true)));
            menu.programs.clear();
            menu.hot = Some(Hot::ListRow(3));
            menu.list = Some(sm::List { rows, top: 2, open: Vec::new() });
        }
        let l = sm::layout(&menu, room);
        let mut fb = Framebuffer::new(l.geo.width, height, 0xFF00_0000);
        sm::paint(&mut fb, &menu, &l);
        fb
    };
    vec![
        ("seven-menu-150", menu_at(seven::Dpi::P150, Hot::Program(1), false, false)),
        ("seven-menu-175", menu_at(seven::Dpi::P175, Hot::Right(1), false, false)),
        ("seven-bar-125", at(seven::Dpi::P125, false)),
        ("seven-bar-150", at(seven::Dpi::P150, false)),
        ("seven-bar-175", at(seven::Dpi::P175, false)),
        ("seven-bar-200", at(seven::Dpi::P200, false)),
        // Brief 120: All Programs opened in place (scrolled, a row under the pointer), and Bevel95's
        // own "Thicker lines at larger sizes" at 1.5 and 2 (Windows 7 never did this).
        ("seven-menu-150-all-programs", menu_at(seven::Dpi::P150, Hot::Program(0), false, true)),
        ("seven-menu-150-thick", menu_at(seven::Dpi::P150, Hot::Program(1), true, false)),
        ("seven-menu-200-thick", menu_at(seven::Dpi::P200, Hot::Right(1), true, false)),
        ("seven-bar-150-thick", at(seven::Dpi::P150, true)),
        ("seven-bar-200-thick", at(seven::Dpi::P200, true)),
        // The fault of 2026-11-26: the bar's Bevel95 submenu at 1.5, laid out as its parent.
        ("seven-menu-bevel95-150", {
            let dpi = seven::Dpi::P150;
            let own = bevel_core::bar_menu::Own { desktop: true, desktop_key: true, find_key: false };
            let mut menu = bevel_core::bar_menu::own_menu_in(own, bevel_core::theme::BarStyle::Seven);
            menu.seven_dpi = Some(dpi);
            menu.hover = Some(1);
            let l = seven::popup::layout(&menu, dpi);
            let mut fb = Framebuffer::new(l.width, l.height, 0xFF00_0000);
            seven::popup::paint(&mut fb, &menu, &l, dpi);
            fb
        }),
        ("seven-bar-narrow", draw(&narrow, 1024)),
        ("seven-bar-paged", paged_fb),
        ("seven-bar-pinned", draw(&empty, 1024)),
        ("seven-bar-running", draw(&busy, 1024)),
        ("seven-bar-wide-tray", draw(&wide, 1024)),
        ("seven-bar-states", draw(&states, 1024)),
        ("seven-bar-buttons", draw(&buttons, 1024)),
    ]
}

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden")
}

#[test]
fn seven_golden_images_match() {
    let mut failures = Vec::new();
    for (name, image) in scenes() {
        let path = golden_dir().join(format!("{name}.png"));
        if !path.exists() {
            failures.push(format!(
                "{name}: missing; `cargo test -p bevel-core --test seven -- --ignored write_seven_golden` writes it"
            ));
            continue;
        }
        let expected = read_png(&path);
        let differ = expected.pixels.iter().zip(&image.pixels).filter(|(a, b)| (*a ^ *b) & 0xFF_FFFF != 0).count();
        if (expected.width, expected.height) != (image.width, image.height) || differ > 0 {
            write_png(&path.with_extension("actual.png"), &image);
            failures.push(format!("{name}: {differ} pixels differ"));
        }
    }
    assert!(failures.is_empty(), "\n{}\n", failures.join("\n"));
}

#[test]
#[ignore = "writes tests/golden/seven-*.png (only these); run it on request"]
fn write_seven_golden() {
    for (name, image) in scenes() {
        let path = golden_dir().join(format!("{name}.png"));
        write_png(&path, &image);
        println!("wrote {}", path.display());
    }
}
