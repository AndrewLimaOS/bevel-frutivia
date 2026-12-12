//! Bevel95's property sheets under the 7 style (Windows 7's look: `theme::WIN7_DIALOGS`, the Aero
//! skin `bevel_core::aero_controls`, Windows 7's frame). The pictures are written to a folder for
//! looking at by the ignored `write_seven_sheets` (`SEVEN_SHEETS_OUT`, default `target/seven-sheets`):
//!
//!     cargo test -p bevel-core --test seven_sheets -- --ignored --nocapture write_seven_sheets

use std::path::{Path, PathBuf};

use bevel_core::aero_controls::Glass;
use bevel_core::config::{StartOptions, TaskbarOptions};
use bevel_core::fb::Framebuffer;
use bevel_core::kit::Form;
use bevel_core::luna_controls::with_hot;
use bevel_core::properties::{Properties, PropertiesWindow, Sheet, Values};
use bevel_core::text::Fonts;
use bevel_core::theme::{BarStyle, Era, WIN7_DIALOGS};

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

fn values() -> Values {
    let era = Era::Win2000;
    Values {
        options: TaskbarOptions::default(),
        start: StartOptions::default(),
        era,
        colors: bevel_core::theme::Depth::TrueColor,
        scale: bevel_core::scale::Scale::ONE,
        start_with_windows: true,
        clock_offset: 300,
        desktop: true,
        programs: bevel_core::programs::Shown::Everything,
        windows_key: bevel_core::config::WindowsKey::Find,
        win_e_classic: true,
        quick_search_all: false,
        battery_percent: false,
        update_check: true,
        windows_display: false,
        seven_thick: false,
        seven_aero: true,
        seven_color: bevel_core::seven::glass::Colorization::default(),
        seven_transparency: true,
        pointers: Default::default(),
        xp_upscaled: true,
        portable: false,
        desktop_shortcuts: false,
        monitor_lines: bevel_core::monitor_lines::Strength::Off,
        folder_tabs: bevel_core::folder::tabs::Place::Off,
        folder_tabs_close: bevel_core::folder::tabs::CloseAt::End,
        bar_style: BarStyle::Seven,
        quick_launch: bevel_core::quick_launch::on_by_default(era),
        group: true,
    }
}

thread_local! {
    /// The pictures are drawn under Windows 7 Basic.
    static BASIC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The glass the pictures are drawn over: one colour (Enable transparency cleared).
const GLASS: u32 = 0xFF6F_8DB4;

/// Page `page` of `sheet` under the 7 style over `GLASS`, the pointer at `hot`.
fn sheet(sheet: Sheet, page: usize, hot: Option<(i32, i32)>) -> Framebuffer {
    let f = Fonts { regular: bevel_core::text::tahoma_cleartype(false), bold: bevel_core::text::tahoma_cleartype(true) };
    let mut p = Properties::new(sheet, Era::Win2000, values());
    p.show_page(page);
    let mut w = PropertiesWindow::new(p, &f);
    w.layout(&f);
    let glass = |fb: Framebuffer| Glass { glass: fb, at: (100, 100), screen: (1920, 1080), basic: BASIC.with(std::cell::Cell::get), active: true };
    w.seven = Some(glass(Framebuffer::new(1, 1, 0)));
    let (width, height) = w.size();
    w.seven = Some(glass(Framebuffer::new(width, height, GLASS)));
    let mut fb = Framebuffer::new(width, height, 0xFF00_0000);
    with_hot(hot, || w.paint(&mut fb, &WIN7_DIALOGS, &f));
    fb
}

#[test]
#[ignore = "writes pictures to look at"]
fn write_seven_sheets() {
    let out = std::env::var_os("SEVEN_SHEETS_OUT").map_or_else(|| PathBuf::from("../target/seven-sheets"), PathBuf::from);
    std::fs::create_dir_all(&out).unwrap();
    for page in 0..Sheet::Bevel95.pages().len() {
        write_png(&out.join(format!("settings-{page}.png")), &sheet(Sheet::Bevel95, page, None));
    }
    for page in 0..Sheet::Taskbar.pages().len() {
        write_png(&out.join(format!("taskbar-{page}.png")), &sheet(Sheet::Taskbar, page, None));
    }
    write_png(&out.join("settings-0-hot-ok.png"), &sheet(Sheet::Bevel95, 0, Some((140, 385))));
    write_png(&out.join("settings-0-hot-close.png"), &sheet(Sheet::Bevel95, 0, Some((330, 8))));
    BASIC.with(|b| b.set(true));
    write_png(&out.join("settings-0-basic.png"), &sheet(Sheet::Bevel95, 0, None));
    BASIC.with(|b| b.set(false));
    // The caption's X held down, and the frame of a window not in front (plain and hot).
    for (name, active, held, hot) in [("close-pressed", true, true, true), ("inactive", false, false, false), ("inactive-hot", false, false, true)] {
        let (w, h) = (354, 413);
        let g = Glass { glass: Framebuffer::new(w, h, GLASS), at: (100, 100), screen: (1920, 1080), basic: false, active };
        let mut fb = Framebuffer::new(w, h, 0xFFF0_F0F0);
        let close = bevel_core::aero_controls::close_button(w, false);
        with_hot(hot.then_some((330, 8)), || bevel_core::aero_controls::frame(&mut fb, &g, "Taskbar and Start Menu Properties", (close, held)));
        write_png(&out.join(format!("frame-{name}.png")), &fb);
    }
    println!("{}", out.display());
}

/// The coverage levels of the contributor's Windows 7 VM's ClearType, white on black (its contrast 1200).
const VM_LEVELS: [u32; 7] = [0, 58, 102, 144, 182, 219, 255];

/// Writes art/assets/fonts/tahoma-11px[-bold]-cleartype.glyphs from the contributor's Windows 7 VM's own letters:
/// `tahomab.ps1`'s capture, black on white (or `tahoma.ps1`'s, white on black) (`TAHOMA_SHOT`, a PNG of the guest's screen) and its advances
/// (`TAHOMA_TXT`). Each letter is drawn white on black in a 24-pixel cell from (16, 14), 40 a row,
/// the bold 6 rows of cells below the regular.
#[test]
#[ignore = "writes art/assets/fonts from the contributor's Windows 7 VM's capture; run on request"]
fn make_tahoma_letters() {
    use bevel_core::text::{Font, Glyph};
    let shot = std::env::var("TAHOMA_SHOT").expect("TAHOMA_SHOT");
    let txt = std::fs::read_to_string(std::env::var("TAHOMA_TXT").expect("TAHOMA_TXT")).unwrap();
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&shot).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = if info.color_type == png::ColorType::Rgba { 4 } else { 3 };
    let at = |x: i32, y: i32| -> [u32; 3] {
        let i = y as usize * info.line_size + x as usize * step;
        [u32::from(buf[i]), u32::from(buf[i + 1]), u32::from(buf[i + 2])]
    };
    // Black on white (the dialogs' letters: GDI's ClearType keeps fewer faint edges than white on
    // black, so these are the ones to store) or white on black, told by the corner.
    let bg = at(0, 0);
    let white = bg == [255, 255, 255];
    let level = |v: u32| {
        let i = VM_LEVELS.iter().position(|&l| l == v).unwrap_or_else(|| panic!("{v} is no level")) as u8;
        if white { 6 - i } else { i }
    };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("art").join("assets").join("fonts");
    // `LETTERS=segoe`: the caption's Segoe UI 9 pt (regular only, w7share/segoe12.ps1) instead.
    let segoe = std::env::var("LETTERS").is_ok_and(|l| l == "segoe");
    let weights: &[i32] = if segoe { &[400] } else { &[400, 700] };
    for (k, &weight) in weights.iter().enumerate() {
        let head = txt.lines().find(|l| l.starts_with(&format!("weight {weight} "))).unwrap();
        let words: Vec<i32> = head.split(' ').filter_map(|w| w.parse().ok()).collect();
        let (height, ascent) = (words[1], words[2]);
        let advances: Vec<(u32, i32)> = txt
            .lines()
            .filter(|l| !l.starts_with("weight"))
            .filter_map(|l| {
                let n: Vec<i32> = l.split(' ').filter_map(|w| w.parse().ok()).collect();
                (n.len() == 3 && n[0] == weight).then(|| (n[1] as u32, n[2]))
            })
            .collect();
        let mut glyphs = Vec::new();
        for (i, &(code, advance)) in advances.iter().enumerate() {
            let i = i as i32;
            let (pen, top) = (10 + (i % 40) * 24 + 6, 10 + (k as i32 * 6 + i / 40) * 24 + 4);
            let inked: Vec<i32> = (pen - 6..pen + 18).filter(|&x| (top - 4..top + 20).any(|y| at(x, y) != bg)).collect();
            assert!((top - 4..top + 20).all(|y| (0..24).all(|dx| y < top + height || at(pen - 6 + dx, y) == bg)), "{code:X}: ink below the cell");
            let (first, last) = (inked.first().copied().unwrap_or(pen), inked.last().copied().unwrap_or(pen - 1));
            let mut levels = Vec::new();
            for y in top..top + height {
                for x in first..=last {
                    levels.extend(at(x, y).map(level));
                }
            }
            let ch = char::from_u32(code).unwrap();
            glyphs.push((Glyph { ch, advance, ink_x: first - pen, ink_w: last - first + 1, ink: Vec::new() }, levels));
        }
        let name = if segoe { "Segoe UI" } else if weight == 700 { "Tahoma Bold" } else { "Tahoma" };
        let font = Font::new_smooth(name.into(), height, ascent, glyphs).unwrap();
        let bytes = font.to_stored_smooth().unwrap();
        let file = if segoe { "segoe-ui-12px-gdi-cleartype.glyphs".to_string() } else { format!("tahoma-11px{}-cleartype.glyphs", if weight == 700 { "-bold" } else { "" }) };
        std::fs::write(dir.join(&file), &bytes).unwrap();
        println!("{file}: {} letters, height {height}, ascent {ascent}", font.glyphs().len());
    }
}


/// Windows 7's ClearType Tahoma keeps the aliased Tahoma 11's advances, so the sheets' layout,
/// made with either, holds.
#[test]
fn the_cleartype_letters_keep_tahomas_advances() {
    let aliased = bevel_core::text::stored("Tahoma", 11, false).unwrap();
    for weight in [false, true] {
        let smooth = bevel_core::text::tahoma_cleartype(weight);
        let aliased = if weight { bevel_core::text::stored("Tahoma", 11, true).unwrap() } else { aliased.clone() };
        assert_eq!((smooth.height, smooth.ascent), (aliased.height, aliased.ascent));
        let wrong: Vec<char> = (' '..='~').filter(|&c| smooth.glyph(c).advance != aliased.glyph(c).advance).collect();
        assert!(wrong.is_empty(), "bold {weight}: {wrong:?}");
    }
}

/// Windows 7's Taskbar and Start Menu Properties, Taskbar page, laid out at the contributor's VM's own child
/// rectangles (sheet7.ps1, the window at (100, 100)) and painted with Bevel95's 7 painters: what
/// the sheets' controls, letters and frame are compared with, pixel by pixel.
fn windows_7s_taskbar_page(glass: Framebuffer) -> Framebuffer {
    // BS_MULTILINE wraps 6 pixels wider than the label's room (Start Menu page's second check box).
    const WRAP_SLACK: i32 = 6;
    use bevel_core::aero_controls as aero;
    use bevel_core::fb::Rect;
    let font = bevel_core::text::tahoma_cleartype(false);
    let (w, h) = (414, 461);
    let mut fb = Framebuffer::new(w, h, 0xFFF0_F0F0);
    let r = |l: i32, t: i32, rr: i32, b: i32| Rect::new(l - 100, t - 100, rr - l, b - t);
    let black = 0xFF00_0000;
    with_hot(None, || {
        // The tabs: the two behind, the page, the one in front over the page's top line.
        let tabs = [(Rect::new(16, 39, 50, 18), "Taskbar"), (Rect::new(66, 39, 65, 18), "Start Menu"), (Rect::new(131, 39, 51, 18), "Toolbars")];
        // `VM_PAGE`: the page in front (0 Taskbar, 1 Start Menu).
        let page: usize = std::env::var("VM_PAGE").ok().and_then(|p| p.parse().ok()).unwrap_or(0);
        for (i, &(t, label)) in tabs.iter().enumerate().filter(|&(i, _)| i != page) {
            let _ = i;
            aero::tab(&mut fb, t, false, false);
            font.draw(&mut fb, t.x + 6, t.y + 3, label, black);
        }
        aero::page(&mut fb, Rect::new(14, 57, 386, 360));
        let (t, label) = tabs[page];
        let front = Rect::new(t.x - 2, t.y - 2, t.w + 4, t.h + 3);
        aero::tab(&mut fb, front, true, page == 0);
        font.draw(&mut fb, t.x + 6, front.y + 3, label, black);
        if page == 0 {
            // Group boxes (their caption on the child's top row, the frame 6 below).
            for (q, label) in [(r(129, 170, 486, 318), "Taskbar appearance"), (r(129, 325, 486, 380), "Notification area"), (r(129, 387, 486, 465), "Preview desktop with Aero Peek")] {
                aero::group_box(&mut fb, font, Rect::new(q.x, q.y + 6, q.w, q.h - 6), label, true);
            }
            // Check boxes: the box 1 down, the label 16 right of it.
            for (q, label, on, focus) in [
                (r(138, 188, 438, 204), "&Lock the taskbar", true, true),
                (r(138, 211, 438, 227), "A&uto-hide the taskbar", false, false),
                (r(138, 234, 438, 250), "Use small &icons", false, false),
                (r(138, 437, 438, 453), "Use Aero &Peek to preview the desktop", true, false),
            ] {
                let y = q.y + (q.h - 13) / 2;
                aero::check_box(&mut fb, q.x, y, on, false, true);
                font.draw_label(&mut fb, (q.x + 16, y), label, i32::MAX, black, true);
                if focus {
                    aero::focus(&mut fb, Rect::new(q.x + 15, y - 1, font.measure_label(label) + 2, font.height + 2));
                }
            }
            // Static text, wrapped at its width.
            for (q, text) in [
                (r(138, 261, 288, 277), "&Taskbar location on screen:"),
                (r(138, 291, 288, 307), "Taskbar &buttons:"),
                (r(138, 343, 395, 369), "Customize which icons and notifications appear in the notification area."),
                (r(138, 404, 468, 430), "Temporarily view the desktop when you move your mouse to the Show desktop button at end of the taskbar."),
            ] {
                for (i, line) in bevel_core::dialog::wrap(font, text, q.w).iter().enumerate() {
                    font.draw_label(&mut fb, (q.x, q.y + 13 * i as i32), line, i32::MAX, black, true);
                }
            }
            for (q, text) in [(r(294, 257, 459, 278), "Bottom"), (r(294, 286, 459, 307), "Always combine, hide labels")] {
                let open = std::env::var("VM_MODE").is_ok_and(|m| m == "drop") && text == "Bottom";
                let field = aero::drop_list(&mut fb, q, Rect::new(q.right() - 18, q.y + 2, 16, q.h - 4), open, true);
                font.draw(&mut fb, field.x + 2, field.y + 2, text, black);
            }
            if std::env::var("VM_MODE").is_ok_and(|m| m == "drop") {
                aero::open_list(&mut fb, font, r(294, 278, 459, 332), &["Bottom", "Left", "Right", "Top"], 0);
            }
        }
        if page == 0 {
            aero::push_button(&mut fb, font, r(400, 343, 475, 366), "&Customize...", false, false, false, true, true);
        }
        if page == 1 {
            aero::group_box(&mut fb, font, r(129, 254, 486, 329), "Privacy", true);
            for (q, text) in [
                (r(129, 170, 384, 196), "To customize how links, icons, and menus look and behave in the Start menu, click Customize."),
                (r(129, 216, 237, 229), "Power &button action:"),
            ] {
                for (i, line) in bevel_core::dialog::wrap(font, text, q.w).iter().enumerate() {
                    font.draw_label(&mut fb, (q.x, q.y + 13 * i as i32), line, i32::MAX, black, false);
                }
            }
            let q = r(243, 211, 393, 232);
            let field = aero::drop_list(&mut fb, q, Rect::new(q.right() - 18, q.y + 2, 16, q.h - 4), false, true);
            font.draw(&mut fb, field.x + 2, field.y + 2, "Shut down", black);
            for (q, label) in [
                (r(139, 270, 475, 286), "Store and display recently opened &programs in the Start menu "),
                (r(139, 292, 475, 325), "Store and display recently opened items in the Start &menu and the taskbar"),
            ] {
                // BS_TOP | BS_MULTILINE: the text from the top, the box one row down.
                let lines = bevel_core::dialog::wrap(font, label, q.w - 16 + WRAP_SLACK);
                aero::check_box(&mut fb, q.x, q.y + 1, true, false, true);
                for (i, line) in lines.iter().enumerate() {
                    font.draw_label(&mut fb, (q.x + 16, q.y + 13 * i as i32), line, i32::MAX, black, false);
                }
            }
            aero::push_button(&mut fb, font, r(406, 166, 486, 189), "&Customize...", false, false, false, true, false);
        }
        let link = r(129, 484, 513, 497);
        let lw = font.draw(&mut fb, link.x, link.y, "How do I customize the taskbar?", 0xFF00_66CC);
        fb.hline(link.x, link.y + 12, lw, 0xFF00_66CC);
        for (q, label, default, enabled) in [
            (r(263, 523, 338, 546), "OK", true, true),
            (r(344, 523, 419, 546), "Cancel", false, true),
            (r(425, 523, 500, 546), "&Apply", false, false),
        ] {
            aero::push_button(&mut fb, font, q, label, default, false, false, enabled, true);
        }
        // `VM_MODE`: the frame as captured: Basic or not, in front or not, the X hot or not.
        let mode = std::env::var("VM_MODE").unwrap_or_default();
        let g = Glass { glass, at: (100, 100), screen: (1920, 955), basic: mode.contains("basic"), active: !mode.contains("inactive") };
        let close = aero::close_button(w, g.basic);
        let hot = mode.contains("hot").then_some((close.x + 20, close.y + 10));
        with_hot(hot, || aero::frame(&mut fb, &g, "Taskbar and Start Menu Properties", (close, false)));
        aero::sheet_icon(&mut fb, &g);
    });
    fb
}

fn read_png(path: &Path) -> Framebuffer {
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = if info.color_type == png::ColorType::Rgba { 4 } else { 3 };
    let mut fb = Framebuffer::new(info.width as i32, info.height as i32, 0);
    for y in 0..fb.height {
        for x in 0..fb.width {
            let i = y as usize * info.line_size + x as usize * step;
            fb.set(x, y, 0xFF00_0000 | u32::from(buf[i]) << 16 | u32::from(buf[i + 1]) << 8 | u32::from(buf[i + 2]));
        }
    }
    fb
}

/// Writes the Taskbar page painted by Bevel95 next to the contributor's VM's (`VM_SHEET`: the 414 x 461 crop)
/// with the differing pixels marked, and counts them in the client and in the frame.
#[test]
#[ignore = "compares with the contributor's Windows 7 VM's capture; run on request"]
fn compare_windows_7s_taskbar_page() {
    let vm = read_png(Path::new(&std::env::var("VM_SHEET").expect("VM_SHEET")));
    // A whole screen: the sheet stands at (100, 100).
    let vm = if vm.width > 414 {
        let mut c = Framebuffer::new(414, 461, 0);
        c.blit(&vm, -100, -100);
        c
    } else {
        vm
    };
    // The glass: Sky (the contributor's VM's colour) over the contributor's VM's desktop where the sheet stands (`VM_BEHIND`:
    // the whole screen, the sheet closed), as the platform makes it (`glass::bare_glass_at`).
    let behind = read_png(Path::new(&std::env::var("VM_BEHIND").expect("VM_BEHIND")));
    let glass = bevel_core::seven::glass::glass(&behind, 100, 100, 414, 461, &bevel_core::seven::glass::Colorization::default());
    let ours = windows_7s_taskbar_page(glass);
    let client = bevel_core::aero_controls::client(414, 461);
    let (mut inside, mut outside) = (0, 0);
    let mut marks = Framebuffer::new(414 * 3, 461, 0xFFFF_FFFF);
    marks.blit(&vm, 0, 0);
    marks.blit(&ours, 414, 0);
    for y in 0..461 {
        for x in 0..414 {
            // The link is Windows 7's own (no Bevel95 sheet has one): left out of the count.
            let link = (28..250).contains(&x) && (383..398).contains(&y);
            let same = link || vm.get(x, y) == ours.get(x, y);
            if !same {
                if client.contains(x, y) { inside += 1 } else { outside += 1 }
            }
            marks.set(828 + x, y, if same { 0xFFFF_FFFF } else { 0xFFFF_0000 });
        }
    }
    write_png(Path::new(&std::env::var("VM_SHEET_OUT").expect("VM_SHEET_OUT")), &marks);
    println!("differing pixels: client {inside}, frame {outside}");
}

/// Windows 7's scroll bar against the contributor's VM's Customize Start Menu list (`VM_SCROLL`, the whole
/// screen: the bar at (465, 204), 17 x 271, its thumb 60 rows from row 221), with its count.
#[test]
#[ignore = "needs the contributor's Windows 7 VM's capture"]
fn compare_windows_7s_scroll_bar() {
    use bevel_core::fb::Rect;
    let vm = read_png(Path::new(&std::env::var("VM_SCROLL").expect("VM_SCROLL")));
    let mut ours = Framebuffer::new(17, 271, 0xFFFF_FFFF);
    with_hot(None, || bevel_core::aero_controls::scroll_bar(&mut ours, Rect::new(0, 0, 17, 271), Rect::new(0, 17, 17, 60), false, false));
    let diff: Vec<(i32, i32)> = (0..271).flat_map(|y| (0..17).map(move |x| (x, y))).filter(|&(x, y)| vm.get(465 + x, 204 + y) != ours.get(x, y)).collect();
    println!("scroll bar: {} of {} pixels differ, rows {:?}", diff.len(), 17 * 271, diff.iter().map(|d| d.1).collect::<std::collections::BTreeSet<_>>());
}
