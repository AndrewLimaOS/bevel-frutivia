//! XP's controls (the kit's Luna skin, `bevel_core::luna_controls`): Bevel95's windows under the XP
//! style, their golden pictures (`tests/golden/winxp-controls-*.png`, written only by the ignored
//! `write_xp_controls_goldens`), and the comparison with the owner's XP Reference PC (ignored: it
//! needs the private captures, `private/probes/xp-programs/whole/*.png`, each window cut alone):
//!
//!     cargo test -p bevel-core --test xp_controls -- --ignored --nocapture xp_controls_match

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::kit::Form;
use bevel_core::luna;
use bevel_core::luna_controls::with_hot;
use bevel_core::text::Fonts;
use bevel_core::theme::{Era, WINXP_DIALOGS};

fn read_png(path: &Path) -> Framebuffer {
    let file = BufReader::new(File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = if info.color_type == png::ColorType::Rgba { 4 } else { 3 };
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

fn fonts() -> (bevel_core::text::Font, bevel_core::text::Font) {
    (bevel_core::text::stored("Tahoma", 11, false).unwrap(), bevel_core::text::stored("Tahoma", 11, true).unwrap())
}

/// `form` painted as the window host paints it under the XP style: XP's dialog colours and Luna
/// controls (`WINXP_DIALOGS`), the pointer at `hot` (form pixels), XP's frame around it.
fn xp<F: Form>(form: &mut F, hot: Option<(i32, i32)>) -> Framebuffer {
    let (regular, bold) = fonts();
    let f = Fonts { regular: &regular, bold: &bold };
    form.layout(&f);
    let (w, h) = form.size();
    let mut fb = Framebuffer::new(w, h, 0);
    let ((), recs) = luna::record(|| with_hot(hot, || form.paint(&mut fb, &WINXP_DIALOGS, &f)));
    let Some(rec) = luna::window_frame(recs, (w, h)) else { return fb };
    let mut out = Framebuffer::new(w, h + rec.taller(), 0);
    out.blit(&fb, 0, rec.taller());
    luna::paint(&mut out, &rec, None, &regular);
    out
}

fn calculator(scientific: bool, hot: Option<usize>, pressed: Option<usize>) -> Framebuffer {
    use bevel_core::calculator::form::{CalculatorWindow, Command, Part};
    let mut w = CalculatorWindow::new(Era::Win2000);
    if scientific {
        w.command(Command::Scientific);
    }
    let (regular, bold) = fonts();
    w.layout(&Fonts { regular: &regular, bold: &bold });
    if let Some(i) = pressed {
        w.set_pressed(Some(Part::Button(i)));
    }
    let at = hot.or(pressed).and_then(|i| w.rect(Part::Button(i))).map(|r| (r.x + r.w / 2, r.y + r.h / 2));
    xp(&mut w, at)
}

fn custom_field() -> Framebuffer {
    use bevel_core::minefield::dialogs::Sheet;
    use bevel_core::minefield::game::Field;
    // As the capture: 16 x 30 with 99 mines, opened from the keyboard (access keys shown).
    let mut s = Sheet::custom(Era::Win2000, Field { width: 30, height: 16, mines: 99 }, (Field::MAX_WIDTH, Field::MAX_HEIGHT));
    s.show_keys();
    xp(&mut s, None)
}

fn best_times() -> Framebuffer {
    use bevel_core::minefield::dialogs::Sheet;
    use bevel_core::minefield::scores::Settings;
    xp(&mut Sheet::best_times(Era::Win2000, &Settings::default()), None)
}

fn solitaire(deck: bool) -> Framebuffer {
    solitaire_with(deck, 0)
}

/// Options or Select Card Back with the back `chosen` (XP's capture chose the astronaut, 9, at random).
fn solitaire_with(deck: bool, chosen: u8) -> Framebuffer {
    use bevel_core::solitaire::choices::Choices;
    use bevel_core::solitaire::settings::Settings;
    let s = Settings { deck: chosen, ..Settings::default() };
    let mut c = if deck { Choices::deck(Era::Win2000, &s) } else { Choices::options(Era::Win2000, &s) };
    // (the capture: opened from the keyboard, the access keys shown)
    c.show_keys();
    xp(&mut c, None)
}

fn about() -> Framebuffer {
    xp(&mut bevel_core::about::AboutWindow::new(Era::Win2000, "1a2b3c4"), None)
}

/// The first-launch welcome over a bar in XP's style (2026-12-04): XP chosen, size 2×.
fn welcome() -> Framebuffer {
    use bevel_core::welcome::{Answers, Welcome, WelcomeWindow};
    let (regular, _) = fonts();
    let answers = Answers { style: bevel_core::theme::BarStyle::Xp, ..Answers::default() };
    xp(&mut WelcomeWindow::new(Welcome::new(answers, bevel_core::scale::Scale::whole(2)), &regular), None)
}

fn question() -> Framebuffer {
    use bevel_core::paint_app::question::SaveQuestion;
    xp(&mut SaveQuestion::new(Era::Win2000, "The text in the Untitled file has changed.\n\nDo you want to save the changes?", false).titled("Notepad"), None)
}

/// XP's delete question `question` (XP SP3, 2026-12-08): to the Recycle Bin it shows the Recycle
/// Bin as it is (`bin_full`); deleted for good, shell32's 161.
fn delete(question: bevel_core::delete_confirm::Question, bin_full: bool) -> Framebuffer {
    let mut w = bevel_core::delete_confirm::ConfirmWindow::new(Era::Win2000, question, false);
    w.bin_full = bin_full;
    xp(&mut w, None)
}

/// Bevel95 Settings' page `page` under the XP style.
fn settings(page: usize) -> Framebuffer {
    sheet_page(bevel_core::properties::Sheet::Bevel95, page)
}

/// XP's Customize Notifications (GitHub issue 13): three icons of now and one remembered, the
/// second selected (its Behavior a drop-down list), the list `open` or not.
fn customize_notifications(open: bool) -> Framebuffer {
    use bevel_core::kit::{Key, Mods};
    use bevel_core::tray_choice::Choice;
    use bevel_core::xp_notify::{Row, XpNotifyWindow};
    let px = |c: u32| bevel_core::fb::Icon { width: 16, height: 16, pixels: (0..256).map(|i| if (i / 16 + i % 16) % 5 == 0 { 0xFF00_0000 } else { 0xFF00_0000 | c }).collect() };
    let row = |c: u32, name: &str, current: bool| Row { picture: Some(px(c)), name: name.into(), current };
    let rows = vec![
        (row(0x3A6EA5, "Volume", true), Choice::Show),
        (row(0x2E8B57, "Mail Checker - 2 new messages", true), Choice::Default),
        (row(0xC08000, "Disk Monitor", true), Choice::Hide),
        (row(0x808080, "Folder Sync", false), Choice::Default),
    ];
    let mut w = XpNotifyWindow::new(Era::Win2000, rows);
    w.key(Key::Down, Mods::default());
    w.key(Key::Down, Mods::default());
    if open {
        w.key(Key::F4, Mods::default());
    }
    xp(&mut w, None)
}

/// A page of Taskbar Properties (`Sheet::Taskbar`) or Bevel95 Settings under the XP style.
fn sheet_page(sheet: bevel_core::properties::Sheet, page: usize) -> Framebuffer {
    use bevel_core::config::{StartOptions, TaskbarOptions};
    use bevel_core::properties::{self, Properties, Values};
    let era = Era::Win2000;
    let values = Values {
        options: TaskbarOptions::default(),
        start: StartOptions::default(),
        era,
        colors: bevel_core::theme::Depth::TrueColor,
        scale: bevel_core::scale::Scale::whole(2),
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
        seven_aero: false,
        seven_color: bevel_core::seven::glass::Colorization::default(),
        seven_transparency: true,
        xp_upscaled: true,
        portable: false,
        desktop_shortcuts: false,
        pointers: Default::default(),
        monitor_lines: bevel_core::monitor_lines::Strength::Off,
        folder_tabs: bevel_core::folder::tabs::Place::Off,
        folder_tabs_close: bevel_core::folder::tabs::CloseAt::End,
        bar_style: bevel_core::theme::BarStyle::Xp,
        quick_launch: bevel_core::quick_launch::on_by_default(era),
        group: true,
    };
    let mut p = Properties::new(sheet, Era::Win2000, values);
    p.show_page(page);
    let (regular, bold) = fonts();
    let f = Fonts { regular: &regular, bold: &bold };
    let l = properties::layout(&p, &f);
    let mut fb = Framebuffer::new(l.width, l.height, 0);
    let ((), recs) = luna::record(|| properties::paint(&mut fb, &WINXP_DIALOGS, &f, &p, &l));
    let Some(rec) = luna::window_frame(recs, (l.width, l.height)) else { return fb };
    let mut out = Framebuffer::new(l.width, l.height + rec.taller(), 0);
    out.blit(&fb, 0, rec.taller());
    luna::paint(&mut out, &rec, None, &regular);
    out
}

fn goldens() -> Vec<(String, Framebuffer)> {
    let mut v: Vec<(String, Framebuffer)> = vec![
        ("winxp-controls-calc-std".into(), calculator(false, None, None)),
        ("winxp-controls-calc-std-hot-7".into(), calculator(false, Some(7), None)),
        ("winxp-controls-calc-std-pressed-7".into(), calculator(false, None, Some(7))),
        ("winxp-controls-calc-sci".into(), calculator(true, None, None)),
        ("winxp-controls-mine-custom".into(), custom_field()),
        ("winxp-controls-mine-best-times".into(), best_times()),
        ("winxp-controls-sol-options".into(), solitaire(false)),
        ("winxp-controls-sol-deck".into(), solitaire(true)),
        ("winxp-controls-about".into(), about()),
        ("winxp-controls-question".into(), question()),
        ("winxp-controls-welcome".into(), welcome()),
    ];
    {
        use bevel_core::delete_confirm::Question;
        v.push(("winxp-controls-delete-file".into(), delete(Question::File("New Text Document".into()), false)));
        v.push(("winxp-controls-delete-folder-bin-full".into(), delete(Question::Folder("New Folder".into()), true)));
        v.push(("winxp-controls-delete-for-good".into(), delete(Question::EmptyOne("New Text Document".into()), true)));
    }
    // XP's message pictures in Hearts' "play again" and Add/Remove Programs' question (pull request
    // #33): PROVISIONAL, no capture of XP's own (added 2026-12-08 so that they are watched).
    v.push(("winxp-controls-hearts-play-again".into(), xp(&mut bevel_core::hearts::dialogs::HeartsDialog::play_again(Era::Win2000), None)));
    {
        let (regular, _) = fonts();
        v.push(("winxp-controls-appwiz-remove-question".into(), xp(&mut bevel_core::appwiz::question::RemoveQuestion::new("test", "Test Program", 800, &regular), None)));
    }
    for page in 0..6 {
        v.push((format!("winxp-controls-settings-{page}"), settings(page)));
    }
    // GitHub issue 13: Taskbar Properties' first page under XP (Hide inactive icons, Customize...)
    // and XP's Customize Notifications.
    v.push(("winxp-controls-taskbar-properties".into(), sheet_page(bevel_core::properties::Sheet::Taskbar, 0)));
    v.push(("winxp-controls-customize-notifications".into(), customize_notifications(false)));
    v.push(("winxp-controls-customize-notifications-open".into(), customize_notifications(true)));
    // XP's Display Properties, the Desktop tab: as it opens (Bliss stretched), and with (None).
    for (name, choice) in [
        ("winxp-display-desktop", bevel_core::display::xp_default()),
        ("winxp-display-desktop-none", bevel_core::display::Choice { wallpaper: None, ..bevel_core::display::xp_default() }),
    ] {
        let (regular, bold) = fonts();
        let props = bevel_core::display::form::DisplayProperties::new_xp(choice);
        let mut w = bevel_core::display::form::DisplayWindow::new(props, &Fonts { regular: &regular, bold: &bold });
        v.push((name.into(), xp(&mut w, None)));
    }
    // With Bevel95's XP desktop there: Customize Desktop... is live.
    {
        use bevel_core::desktop_icons::System;
        let (regular, bold) = fonts();
        let f = Fonts { regular: &regular, bold: &bold };
        let mut props = bevel_core::display::form::DisplayProperties::new_xp(bevel_core::display::xp_default());
        props.set_xp_icons(XP_ICONS.iter().map(|&s| (s, true, true)).collect());
        let mut w = bevel_core::display::form::DisplayWindow::new(props, &f);
        v.push(("winxp-display-desktop-customize".into(), xp(&mut w, None)));
        // A Background list longer than its rows (five pictures of the person's added): XP's scroll bar.
        let mut props = bevel_core::display::form::DisplayProperties::new_xp(bevel_core::display::xp_default());
        for i in 1..=5 {
            props.add_own(&format!("C:\\Pictures\\Photo {i}.jpg"));
        }
        let mut w = bevel_core::display::form::DisplayWindow::new(props, &f);
        v.push(("winxp-display-desktop-scrolled".into(), xp(&mut w, None)));
        // Desktop Items: every box ticked; some unticked; Internet Explorer's program missing (its
        // box grayed).
        let all: Vec<(System, bool)> = XP_ICONS.iter().map(|&s| (s, true)).collect();
        let some: Vec<(System, bool)> = XP_ICONS.iter().map(|&s| (s, matches!(s, System::MyComputer | System::RecycleBin))).collect();
        for (name, icons, missing) in [
            ("winxp-display-items", all.clone(), vec![]),
            ("winxp-display-items-some", some, vec![]),
            ("winxp-display-items-grayed", all, vec![System::InternetExplorer]),
        ] {
            let mut items = bevel_core::display::items::DesktopItems::new(icons, missing, &f);
            v.push((name.into(), xp(&mut items, None)));
        }
    }
    v
}

/// The XP desktop's own icons, in Desktop Items' order of the template.
const XP_ICONS: [bevel_core::desktop_icons::System; 5] = {
    use bevel_core::desktop_icons::System;
    [System::MyDocuments, System::MyComputer, System::MyNetworkPlaces, System::InternetExplorer, System::RecycleBin]
};

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden").join(format!("{name}.png"))
}

#[test]
fn xp_controls_golden_images_match() {
    for (name, image) in goldens() {
        let path = golden_path(&name);
        assert!(path.exists(), "{name} missing; `cargo test -p bevel-core --test xp_controls -- --ignored write_xp_controls_goldens` writes it");
        let expected = read_png(&path);
        let opaque: Vec<u32> = image.pixels.iter().map(|p| p | 0xFF00_0000).collect();
        if expected.pixels != opaque || (expected.width, expected.height) != (image.width, image.height) {
            write_png(&path.with_extension("actual.png"), &image);
            panic!("{name} differs from its golden picture (the actual one written beside it)");
        }
    }
}

#[test]
#[ignore = "writes tests/golden/winxp-controls-*.png (only these); run it on request"]
fn write_xp_controls_goldens() {
    for (name, image) in goldens() {
        write_png(&golden_path(&name), &image);
        println!("wrote {}", golden_path(&name).display());
    }
}

fn whole(scene: &str) -> Option<Framebuffer> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().map(|a| a.join("private").join("probes").join("xp-programs").join("whole")).find(|d| d.exists())?;
    let path = dir.join(format!("{scene}.png"));
    path.exists().then(|| read_png(&path))
}

/// (compared, differing, largest difference) inside `r`, leaving out `masks`.
fn count(a: &Framebuffer, b: &Framebuffer, r: Rect, masks: &[Rect]) -> (u32, u32, u32) {
    let mut c = (0, 0, 0);
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            if masks.iter().any(|m| m.contains(x, y)) || x >= a.width.min(b.width) || y >= a.height.min(b.height) {
                continue;
            }
            let (p, q) = (a.get(x, y), b.get(x, y));
            let d = [16, 8, 0].iter().map(|&k| (((p >> k) & 0xFF) as i32 - ((q >> k) & 0xFF) as i32).unsigned_abs()).max().unwrap();
            c.0 += 1;
            if d > 0 {
                c.1 += 1;
                c.2 = c.2.max(d);
            }
        }
    }
    c
}

/// Against the owner's XP: the client area of each window (under the frame and menu bar, which
/// `xp_frame` compares) and each named control's rectangle, honest counts; the pointer drawn into
/// the captures of a button under it is left out.
#[test]
#[ignore = "needs the private captures of the owner's XP"]
fn xp_controls_match_the_owners_xp() {
    let keep = std::env::var("BEVEL95_KEEP").is_ok();
    let report = |scene: &str, ours: &Framebuffer, top: i32, parts: &[(&str, Rect)], masks: &[Rect]| {
        let Some(xp) = whole(scene) else {
            println!("{scene}: no capture");
            return;
        };
        println!("{scene}: size ours {}x{}, XP {}x{}", ours.width, ours.height, xp.width, xp.height);
        let client = Rect::new(3, top, xp.width - 6, xp.height - top - 3);
        let c = count(ours, &xp, client, masks);
        println!("  client {}/{} differ (max {})", c.1, c.0, c.2);
        for (name, r) in parts {
            let c = count(ours, &xp, *r, masks);
            println!("  {name}: {}/{} differ (max {})", c.1, c.0, c.2);
        }
        if keep {
            write_png(&std::env::temp_dir().join(format!("ours-{scene}.png")), ours);
        }
    };
    // Calculator (window = client + 3, 49): the client's corner at (3, 49).
    let cl = |x: i32, y: i32, w: i32, h: i32| Rect::new(3 + x, 49 + y, w, h);
    let calc_parts = [("display", cl(8, 2, 239, 23)), ("memory box", cl(12, 39, 27, 26)), ("key 7", cl(48, 70, 36, 29)), ("Backspace", cl(55, 37, 63, 29))];
    let pointer = [cl(66, 85, 30, 30)];
    report("calc-std-fresh", &calculator(false, None, None), 49, &calc_parts, &[]);
    report("calc-std-hot-7", &calculator(false, Some(7), None), 49, &calc_parts, &pointer);
    report("calc-std-pressed-7", &calculator(false, None, Some(7)), 49, &calc_parts, &pointer);
    let sci_parts = [("display", cl(8, 2, 458, 23)), ("bases group", cl(8, 29, 212, 27)), ("angles group", cl(221, 29, 245, 27)), ("Inv/Hyp group", cl(8, 61, 126, 27))];
    report("calc-sci-fresh", &calculator(true, None, None), 49, &sci_parts, &[]);
    // Dialogs (client from (3, 29)).
    report("mine-custom", &custom_field(), 29, &[], &[]);
    report("mine-best-times", &best_times(), 29, &[], &[]);
    report("sol-options", &solitaire(false), 29, &[], &[]);
    report("sol-deck", &solitaire_with(true, 9), 29, &[], &[]);
    // XP's message box (`ctl-msgbox-error`: Run's "cannot find", 485 x 126) against Bevel95's message box
    // with the same words: the icon (XP's error there, Bevel95's warning here) counted apart.
    // (broken where XP broke it: the wrapping width is not what is compared here)
    let text = "Windows cannot find 'nosuchprogram'. Make sure you typed the name correctly, and\nthen try again. To search for a file, click the Start button, and then click Search.";
    let mut m = bevel_core::paint_app::question::SaveQuestion::message(Era::Win2000, text, "nosuchprogram");
    let ours = xp(&mut m, None);
    let icon = [Rect::new(14, 40, 32, 32)];
    report("ctl-msgbox-error", &ours, 29, &[("icon", icon[0]), ("text", Rect::new(60, 40, 420, 30)), ("OK", Rect::new(200, 85, 85, 30))], &[]);
}
