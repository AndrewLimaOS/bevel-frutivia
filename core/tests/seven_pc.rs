//! Windows 7 against the owner's own Windows 7 (brief 116): the Reference PC's captures
//! (`private/reference/refs/vm/win7-truecolor-*.png`) and Windows' own pictures taken from its
//! files (`private/probes/win7-pc/theme`). Every test here is ignored: the material is private,
//! found through BEVEL95_PRIVATE or the `private` folder above this checkout.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::seven::{self, Orb, Press, SevenBar, Slot, SlotKind};

/// The private folder: BEVEL95_PRIVATE, or `private` in this folder or any folder above it.
fn private() -> PathBuf {
    if let Ok(p) = std::env::var("BEVEL95_PRIVATE") {
        return PathBuf::from(p);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("private"))
        .find(|d| d.join("probes").join("win7-pc").exists())
        .expect("the private folder with probes/win7-pc")
}

/// A PNG as 0xAARRGGBB pixels (an RGB file opaque).
fn read_png(path: &Path) -> Framebuffer {
    let file = BufReader::new(File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        other => panic!("{}: {other:?}", path.display()),
    };
    let pixels = buf[..info.line_size * info.height as usize]
        .chunks(step)
        .map(|c| match step {
            4 => (u32::from(c[3]) << 24) | (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]),
            3 => 0xFF00_0000 | (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]),
            2 => (u32::from(c[1]) << 24) | (u32::from(c[0]) * 0x01_0101),
            _ => 0xFF00_0000 | (u32::from(c[0]) * 0x01_0101),
        })
        .collect();
    Framebuffer { width: info.width as i32, height: info.height as i32, pixels }
}

fn capture(name: &str) -> Framebuffer {
    read_png(&private().join("reference").join("refs").join("vm").join(format!("win7-truecolor-{name}.png")))
}

fn theme_image(id: u32) -> Framebuffer {
    read_png(&private().join("probes").join("win7-pc").join("theme").join("aero").join("IMAGE").join(format!("{id}.png")))
}

fn explorer_png(id: u32) -> Framebuffer {
    read_png(&private().join("probes").join("win7-pc").join("theme").join("explorer").join("png").join(format!("{id}.png")))
}

/// Premultiplied `src` over opaque `dst`, rounded as Windows: dst*(255-a)/255 + src.
fn over_premultiplied(dst: u32, src: u32) -> u32 {
    let a = src >> 24;
    let ch = |s: u32| {
        let (sv, dv) = ((src >> s) & 0xFF, (dst >> s) & 0xFF);
        (sv + (dv * (255 - a) + 127) / 255).min(255)
    };
    0xFF00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// Straight `src` over opaque `dst`.
fn over_straight(dst: u32, src: u32) -> u32 {
    let a = src >> 24;
    let ch = |s: u32| {
        let (sv, dv) = ((src >> s) & 0xFF, (dst >> s) & 0xFF);
        (sv * a + dv * (255 - a) + 127) / 255
    };
    0xFF00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

fn rgb(p: u32) -> u32 {
    p & 0xFF_FFFF
}

// ---- the comparisons (brief 116, step 7) ----

/// One part's counts: equal, differ, masked (letters and live icons).
type Counts = std::collections::BTreeMap<String, (usize, usize, usize)>;

fn count(rows: &mut Counts, part: &str, masked: bool, equal: bool) {
    let e = rows.entry(part.to_string()).or_default();
    if masked {
        e.2 += 1;
    } else if equal {
        e.0 += 1;
    } else {
        e.1 += 1;
    }
}

/// The owner's bar at 100%: 1024 wide, the bar's top at row 728; two notification icons, the
/// clock's space 70 (its letters masked: the stand-in font).
fn bar_scene(slots: Vec<Slot>, orb: Orb, arrow: Press, show: Press) -> SevenBar {
    SevenBar {
        orb,
        slots,
        tray_icons: vec![Icon { width: 16, height: 16, pixels: vec![0; 256] }; 2],
        arrow,
        arrow_open: false,
        show_desktop: show,
        pages: Press::Normal,
        tray_boxes: Vec::new(),
        clock_box: Press::Normal,
        language: String::new(),
        language_box: Press::Normal,
        time: String::new(),
        date: String::new(),
        clock_space: 70,
        glass: None,
    }
}

/// Paints `bar` and counts by part against the capture's bar.
fn compare_bar(shot: &Framebuffer, top: i32, bar: &SevenBar) -> Counts {
    let l = seven::layout(shot.width, bar.slots.len(), bar.tray_icons.len(), bar.clock_space);
    compare_bar_in(shot, top, bar, &l)
}

/// `compare_bar` with the layout given (a page of a full bar).
fn compare_bar_in(shot: &Framebuffer, top: i32, bar: &SevenBar, l: &seven::Layout) -> Counts {
    let w = shot.width;
    let font = l.dpi.letters(false);
    let paint = |bar: &SevenBar| {
        let mut fb = Framebuffer::new(w, l.height, 0xFF00_0000);
        seven::paint(&mut fb, bar, l, font);
        fb
    };
    // The clock (brief 120: Windows 7's own letters, counted): the captures' time is not written
    // down, so the minute between 3:00 and 3:59 PM on the captures' day that fits best is taken.
    let in_clock = |x: i32| x >= l.clock.0 && x <= l.clock.1;
    let fb = if bar.time.is_empty() {
        (0..60)
            .map(|m| paint(&SevenBar { time: format!("3:{m:02} PM"), date: "11/25/2026".into(), ..bar.clone() }))
            .max_by_key(|fb| (0..l.height).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| in_clock(x) && rgb(fb.get(x, y)) == rgb(shot.get(x, top + y))).count())
            .unwrap()
    } else {
        paint(bar)
    };
    let mut rows = Counts::new();
    let side = l.dpi.icon();
    for y in 0..l.height {
        for x in 0..w {
            let slot = l.slots.iter().position(|r| r.contains(x, y));
            let icon_box = slot.is_some_and(|i| {
                let r = l.slots[i];
                Rect::new(r.x + seven::icon_x(l.dpi, r.w, bar.slots[i].windows), (l.height - side) / 2, side, side).contains(x, y)
            }) || l.tray_icons.iter().any(|r| r.contains(x, y));
            let letters = x >= l.clock.0 && x <= l.clock.1;
            let part = if x <= l.dpi.left_zone_end() {
                format!("orb {:?}", bar.orb)
            } else if let Some(i) = slot {
                let s = &bar.slots[i];
                format!("slot {:?}{}{}{} x{}", s.kind, if s.hot { " hot" } else { "" }, if s.pressed { " pressed" } else { "" }, if s.windows > 1 { format!(" {} windows", s.windows) } else { String::new() }, l.slots[i].x)
            } else if l.pages.is_some_and(|p| p.contains(x, y)) {
                format!("page arrows {:?}", bar.pages)
            } else if l.arrow_button.contains(x, y) {
                format!("arrow button {:?}", bar.arrow)
            } else if x >= l.show_desktop.x {
                format!("show desktop {:?}", bar.show_desktop)
            } else if letters {
                "clock (letters)".into()
            } else {
                "bar".into()
            };
            if letters && rgb(fb.get(x, y)) != rgb(shot.get(x, top + y)) && std::env::var_os("CLOCKDIFF").is_some() {
                println!("    clock differs at {x},{y}: mine {:06X} shot {:06X}", rgb(fb.get(x, y)), rgb(shot.get(x, top + y)));
            }
            count(&mut rows, &part, icon_box, rgb(fb.get(x, y)) == rgb(shot.get(x, top + y)));
        }
    }
    rows
}

fn print_counts(name: &str, rows: &Counts, wrong: &mut Vec<String>) {
    println!("{name}: part | equal | differ | masked");
    for (part, (eq, ne, m)) in rows {
        println!("  {part:<44} {eq:>7} {ne:>7} {m:>7}");
        // The letters (brief 120: Windows 7's own, ClearType) are reported, not counted: the
        // program names' ink and the clock's edges keep a step Windows' seven levels do not hold,
        // the search hint is greyscale in Windows, and one 125% session drew another ClearType.
        if *ne > 0 && !part.contains("letters") {
            wrong.push(format!("{name} {part}: {ne} differ"));
        }
    }
}

/// The bar at 100% against the owner's captures, by part: 0 differing pixels wanted outside the
/// clock's letters and the live icons (the coloured light Windows draws in code over a running
/// button under the pointer is left out: those parts are reported, not counted as faults).
/// Every state the second slot (Explorer, pinned) can be in: not running, or running or in front,
/// with one, two or three windows, under the pointer or not, pressed or not.
fn explorer_states() -> Vec<Slot> {
    let mut out = vec![Slot::new(SlotKind::Pinned, None)];
    for kind in [SlotKind::Running, SlotKind::Front] {
        for windows in 1..=3 {
            for (hot, pressed) in [(false, false), (true, false), (true, true)] {
                out.push(Slot { hot, pressed, windows, ..Slot::new(kind, None) });
            }
        }
    }
    out
}

/// The bar at 100% against the owner's captures, by part: 0 differing pixels wanted outside the
/// clock's letters and the live icons (the coloured light Windows draws in code over a running
/// button under the pointer is left out: those captures are reported, not counted as faults).
/// Each capture's Explorer slot and its count of notification icons (2 or 3: the Action Center's
/// flag came and went) are those that fit it best; the report says which.
#[test]
#[ignore = "reads the owner's private Windows 7 captures (BEVEL95_PRIVATE or private/)"]
fn seven_bar_matches_the_owners_pc() {
    let pinned = |hot: bool, pressed: bool| Slot { hot, pressed, ..Slot::new(SlotKind::Pinned, None) };
    let n = Press::Normal;
    // (capture, orb, arrow, show desktop, IE pinned under the pointer / pressed, the light left out)
    type Scene<'a> = (&'a str, Orb, Press, Press, (bool, bool), bool);
    let scenes: Vec<Scene> = vec![
        ("desktop", Orb::Normal, n, n, (false, false), false),
        ("startmenu", Orb::MenuOpen, n, n, (false, false), false),
        ("orb-hot", Orb::Hot, n, n, (false, false), false),
        ("orb-pressed", Orb::Pressed, n, n, (false, false), false),
        ("showdesktop-hot", Orb::Normal, n, Press::Hot, (false, false), false),
        ("showdesktop-pressed", Orb::Normal, n, Press::Pressed, (false, false), false),
        ("tray-arrow-hot", Orb::Normal, Press::Hot, n, (false, false), false),
        ("tray-arrow-pressed", Orb::Normal, Press::Pressed, n, (false, false), false),
        // IE's own colours light the pinned slot under the pointer and pressed: left out.
        ("task-pinned-hot", Orb::Normal, n, n, (true, false), true),
        ("task-pinned-pressed", Orb::Normal, n, n, (true, true), true),
        ("task-running", Orb::Normal, n, n, (false, false), false),
        ("task-running-front", Orb::Normal, n, n, (false, false), false),
        ("task-running-hot", Orb::Normal, n, n, (false, false), true),
        ("task-running-pressed", Orb::Normal, n, n, (false, false), true),
        ("task-running-front-hot", Orb::Normal, n, n, (false, false), true),
        ("task-two", Orb::Normal, n, n, (false, false), false),
        ("task-three", Orb::Normal, n, n, (false, false), false),
        ("task-two-front", Orb::Normal, n, n, (false, false), false),
        ("task-three-front", Orb::Normal, n, n, (false, false), false),
        ("task-two-hot", Orb::Normal, n, n, (false, false), true),
        ("task-three-hot", Orb::Normal, n, n, (false, false), true),
    ];
    let mut wrong = Vec::new();
    let mut light = Vec::new();
    for (name, orb, arrow, show, ie, lit) in scenes {
        let shot = capture(name);
        let mut best: Option<(usize, String, Counts)> = None;
        for explorer in explorer_states() {
            for icons in [2, 3] {
                let mut bar = bar_scene(vec![pinned(ie.0, ie.1), explorer.clone(), pinned(false, false)], orb, arrow, show);
                bar.tray_icons.clear();
                bar.tray_icons.resize(icons, Icon { width: 16, height: 16, pixels: vec![0; 256] });
                let rows = compare_bar(&shot, 728, &bar);
                let differ: usize = rows.values().map(|r| r.1).sum();
                if best.as_ref().is_none_or(|b| differ < b.0) {
                    let what = format!("Explorer {:?}, {} window(s){}{}; {icons} icons", explorer.kind, explorer.windows, if explorer.hot { ", under the pointer" } else { "" }, if explorer.pressed { ", pressed" } else { "" });
                    best = Some((differ, what, rows));
                }
            }
        }
        let (_, what, rows) = best.unwrap();
        let title = format!("{name} [{what}]{}", if lit { " (the coloured light left out)" } else { "" });
        print_counts(&title, &rows, if lit { &mut light } else { &mut wrong });
    }
    println!("not counted (the light): {light:?}");
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

/// Brief 125: the box of hidden icons against the owner's captures at 100% (`tray-arrow-open` and
/// `-open-hot`: two icons hidden, the box at 825, 637, Windows' "Customize..." line under its
/// icons, which Bevel95 leaves out, so Bevel95's box is shorter): its place (the same columns; the
/// bottom row above the bar in both), and from its top row down to the line where Windows'
/// Customize band begins, the frame and the face round the icons' grid (the icons masked: live
/// pictures). Also the bar with the box open: its arrow's button as `Press::Pressed` (the button's
/// state while the box shows), every part counted as in `seven_bar_matches_the_owners_pc`.
#[test]
#[ignore = "reads the owner's private Windows 7 captures (BEVEL95_PRIVATE or private/)"]
fn seven_tray_box_matches_the_owners_pc() {
    use bevel_core::seven::overflow;
    let mut wrong = Vec::new();
    let zone = seven::layout(1024, 0, 2, 70).zone;
    let l = overflow::layout(seven::Dpi::P100, 2, false);
    let mut fb = Framebuffer::new(l.width, l.height, 0);
    overflow::paint(&mut fb, &l, &[None, None], &[]);
    let (x, y) = overflow::place(seven::overflow_centre(seven::Dpi::P100, zone), 728, l.width, l.height, Rect::new(0, 0, 1024, 768));
    // Windows' box (measured): columns 825..923, rows 637..727, its Customize band from row 684
    // (since GitHub issue 13 Bevel95's box has it too: the whole box is compared, the link's
    // letters reported apart).
    let top = 637;
    println!("the box: {}x{} at {x},{y} (Windows' at 825,{top}, 99x91)", l.width, l.height);
    if (x, y, l.width, l.height) != (825, top, 99, 91) {
        wrong.push(format!("the box's place or size: {x},{y}, {}x{}", l.width, l.height));
    }
    let mut letters = Vec::new();
    for name in ["tray-arrow-open", "tray-arrow-open-hot"] {
        let shot = capture(name);
        let mut rows = Counts::new();
        let mut link = Counts::new();
        for yy in 0..l.height {
            for xx in 0..l.width {
                let icon = l.icons.iter().any(|r| r.contains(xx, yy));
                let same = rgb(fb.get(xx, yy)) == rgb(shot.get(x + xx, top + yy));
                if l.customize.contains(xx, yy) {
                    count(&mut link, "box: the Customize... letters", false, same);
                    continue;
                }
                let part = if yy == 0 || xx == 0 || xx == l.width - 1 || yy == l.height - 1 {
                    "box: frame"
                } else if l.band.contains(xx, yy) {
                    "box: Customize band"
                } else {
                    "box: face round the grid"
                };
                count(&mut rows, part, icon, same);
            }
        }
        // (In `-hot` Windows' tooltip of the arrow lies over the box's bottom: reported only.)
        print_counts(&format!("{name} (the box)"), &rows, if name.ends_with("hot") { &mut letters } else { &mut wrong });
        print_counts(&format!("{name} (the link)"), &link, &mut letters);
    }
    println!("reported (the link's letters: ClearType's coloured fringes; the -hot capture's tooltip): {letters:?}");
    // The bar while the box is open: the arrow's button in its open state (the fourth, cut from
    // `tray-arrow-open`), the rest as the bar's comparison does it (Explorer's slot and the icons'
    // count that fit best). With the pointer on the button too (`-open-hot`): reported only (the
    // pointer and a light round it there; that state is not cut).
    let pinned = |hot: bool, pressed: bool| Slot { hot, pressed, ..Slot::new(SlotKind::Pinned, None) };
    let mut reported = Vec::new();
    for name in ["tray-arrow-open", "tray-arrow-open-hot"] {
        let shot = capture(name);
        let mut best: Option<(usize, Counts)> = None;
        for explorer in explorer_states() {
            for icons in [2, 3] {
                let mut bar = bar_scene(vec![pinned(false, false), explorer.clone(), pinned(false, false)], Orb::Normal, Press::Normal, Press::Normal);
                bar.arrow_open = true;
                bar.tray_icons.resize(icons, Icon { width: 16, height: 16, pixels: vec![0; 256] });
                let rows = compare_bar(&shot, 728, &bar);
                let differ: usize = rows.values().map(|r| r.1).sum();
                if best.as_ref().is_none_or(|b| differ < b.0) {
                    best = Some((differ, rows));
                }
            }
        }
        let (_, rows) = best.unwrap();
        let title = format!("{name} (the bar, the box open)");
        print_counts(&title, &rows, if name.ends_with("hot") { &mut reported } else { &mut wrong });
    }
    println!("reported, not counted: {reported:?}");
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

/// The bar at 125% and 150% (brief 116, step 5) against the owner's captures, by part: 0 differing
/// pixels wanted outside the clock's letters and the icons (the pinned IE under the pointer and the
/// running Explorer under the pointer carry the coloured light: reported, not counted). The clock's
/// space (its width is the caller's: PROVISIONAL) is the one that puts the zone where the capture
/// has it (825 and 781).
#[test]
#[ignore = "reads the owner's private Windows 7 captures (BEVEL95_PRIVATE or private/)"]
fn seven_bar_matches_the_owners_pc_at_125_and_150() {
    use bevel_core::seven::Dpi;
    let n = Press::Normal;
    let pinned = |hot: bool| Slot { hot, ..Slot::new(SlotKind::Pinned, None) };
    // (capture, scale, bar top, zone, orb, IE under the pointer, Explorer's slot, light)
    type Scene<'a> = (&'a str, Dpi, i32, i32, Orb, bool, Slot, bool);
    let mut scenes: Vec<Scene> = Vec::new();
    for (p, dpi, top, zone) in [("dpi125", Dpi::P125, 720, 825), ("dpi150", Dpi::P150, 712, 781)] {
        let name = |s: &str| -> &'static str { Box::leak(format!("{p}-{s}").into_boxed_str()) };
        scenes.push((name("desktop"), dpi, top, zone, Orb::Normal, false, pinned(false), false));
        scenes.push((name("orb-hot"), dpi, top, zone, Orb::Hot, false, pinned(false), false));
        scenes.push((name("task-running"), dpi, top, zone, Orb::Normal, false, Slot::new(SlotKind::Running, None), false));
        scenes.push((name("task-running-front"), dpi, top, zone, Orb::Normal, false, Slot::new(SlotKind::Front, None), false));
        scenes.push((name("task-running-hot"), dpi, top, zone, Orb::Normal, false, Slot { hot: true, ..Slot::new(SlotKind::Running, None) }, true));
        scenes.push((name("task-pinned-hot"), dpi, top, zone, Orb::Normal, true, pinned(false), true));
    }
    let mut wrong = Vec::new();
    let mut light = Vec::new();
    for (name, dpi, top, zone, orb, ie_hot, explorer, lit) in scenes {
        let shot = capture(name);
        let space = (20..200).find(|&c| seven::layout_at(dpi, shot.width, 3, 2, c).zone == zone).expect("a clock space for the zone");
        let mut bar = bar_scene(vec![pinned(ie_hot), explorer, pinned(false)], orb, n, n);
        bar.clock_space = space;
        let l = seven::layout_at(dpi, shot.width, 3, 2, space);
        let rows = compare_bar_in(&shot, top, &bar, &l);
        // The orb at 125%: 4 pixels a step off at the glow's edge (the premultiplication's
        // rounding, not found); under the pointer the captures keep a trace of the pointer's
        // removal (6 and 60 pixels): reported, not counted.
        let orb_allowed = match (dpi, orb) {
            (_, Orb::Hot) => usize::MAX,
            (Dpi::P125, _) => 4,
            _ => 0,
        };
        let mut found = Vec::new();
        print_counts(&format!("{name}{}", if lit { " (the coloured light left out)" } else { "" }), &rows, &mut found);
        for (part, (_, ne, _)) in &rows {
            if *ne == 0 || (part.starts_with("orb") && *ne <= orb_allowed) || part.contains("letters") {
                continue;
            }
            if lit { &mut light } else { &mut wrong }.push(format!("{name} {part}: {ne} differ"));
        }
    }
    println!("not counted (the light): {light:?}");
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

/// The bar at 125%, 150%, 175% and 200% (brief 118: every scale by Windows 7's own rule) against
/// the owner's captures, by part: for each capture the count of slots and each slot's state that
/// fit it best (pinned, running or in front, one to three windows), the clock's space putting the
/// zone where the capture has it. 0 differing pixels wanted outside the letters and icons.
#[test]
#[ignore = "reads the owner's private Windows 7 captures (BEVEL95_PRIVATE or private/)"]
fn seven_bar_matches_the_owners_pc_at_every_scale() {
    use bevel_core::seven::Dpi;
    let mut states = vec![Slot::new(SlotKind::Pinned, None)];
    for kind in [SlotKind::Running, SlotKind::Front] {
        for windows in 1..=3 {
            states.push(Slot { windows, ..Slot::new(kind, None) });
        }
    }
    let scenes = [
        ("dpi125-desktop", Dpi::P125, 720, 825, Orb::Normal),
        ("s125-bar-front-notepad", Dpi::P125, 720, 825, Orb::Normal),
        ("dpi150-desktop", Dpi::P150, 712, 781, Orb::Normal),
        ("s150-bar-front-notepad", Dpi::P150, 712, 781, Orb::Normal),
        ("s175-desktop", Dpi::P175, 704, 749, Orb::Normal),
        ("s175-bar-front-notepad", Dpi::P175, 704, 749, Orb::Normal),
        ("s175-orb-hot", Dpi::P175, 704, 749, Orb::Hot),
        ("s200-desktop", Dpi::P200, 696, 713, Orb::Normal),
        ("s200-bar-front-notepad", Dpi::P200, 696, 713, Orb::Normal),
        ("s200-orb-hot", Dpi::P200, 696, 713, Orb::Hot),
    ];
    let mut wrong = Vec::new();
    for (name, dpi, top, measured_zone, orb) in scenes {
        let shot = capture(name);
        // The zone where this capture has it (its tray may hold other icons than the desktop's):
        // the first column from 300 whose row 2 is the end zone's colour for 8 columns on.
        let zone = (300..shot.width - 30)
            .find(|&x| (0..8).all(|k| rgb(shot.get(x + k, top + 2)) == 0x8194AA))
            .unwrap_or(measured_zone);
        if zone != measured_zone {
            println!("{name}: the zone at {zone} (the desktop's at {measured_zone})");
        }
        let mut best: Option<(usize, String, Counts)> = None;
        for icons in [2usize, 3] {
            let Some(space) = (10..300).find(|&c| seven::layout_at(dpi, shot.width, 3, icons, c).zone == zone) else { continue };
            for count in 3..=5usize {
                let mut bar = bar_scene(vec![Slot::new(SlotKind::Pinned, None); count], orb, Press::Normal, Press::Normal);
                bar.tray_icons.resize(icons, Icon { width: 16, height: 16, pixels: vec![0; 256] });
                bar.clock_space = space;
                let l = seven::layout_at(dpi, shot.width, count, icons, space);
                for i in 0..count {
                    let mut pick = (usize::MAX, 0);
                    for (k, s) in states.iter().enumerate() {
                        bar.slots[i] = s.clone();
                        let rows = compare_bar_in(&shot, top, &bar, &l);
                        let d: usize = rows.iter().filter(|(p, _)| p.ends_with(&format!(" x{}", l.slots[i].x))).map(|(_, r)| r.1).sum();
                        if d < pick.0 {
                            pick = (d, k);
                        }
                    }
                    bar.slots[i] = states[pick.1].clone();
                }
                let rows = compare_bar_in(&shot, top, &bar, &l);
                let differ: usize = rows.values().map(|r| r.1).sum();
                if best.as_ref().is_none_or(|b| differ < b.0) {
                    best = Some((differ, format!("{count} slots, {icons} icons"), rows));
                }
            }
        }
        let (_, what, rows) = best.expect("a layout for the capture");
        print_counts(&format!("{name} [{what}]"), &rows, &mut Vec::new());
        // Reported, not counted: the orb at 125% (4 pixels a step off: the premultiplication's
        // rounding), under the pointer at every scale (the captures' pointer trace).
        for (part, (_, ne, _)) in &rows {
            let allowed = part.starts_with("orb") && (orb == Orb::Hot || (dpi == Dpi::P125 && *ne <= 4));
            if *ne > 0 && !allowed && !part.contains("letters") {
                wrong.push(format!("{name} {part}: {ne} differ"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

/// Where Windows 7 put the clock's two lines at each scale: the shift (right, down) of the time's
/// and the date's line from where `seven::paint` puts them that leaves the fewest differing pixels.
#[test]
#[ignore = "a probe: the clock's lines at every scale"]
fn probe_clock_lines() {
    for (name, dpi, top, zone) in [
        ("desktop", Dpi::P100, 728, 864),
        ("s125-bar-front-notepad", Dpi::P125, 720, 825),
        ("s150-bar-front-notepad", Dpi::P150, 712, 781),
        ("s175-desktop", Dpi::P175, 704, 749),
        ("s200-desktop", Dpi::P200, 696, 713),
    ] {
        let shot = capture(name);
        let icons = 2;
        let Some(space) = (10..300).find(|&c| seven::layout_at(dpi, shot.width, 3, icons, c).zone == zone) else { continue };
        let l = seven::layout_at(dpi, shot.width, 3, icons, space);
        let font = dpi.letters(false);
        let (time_row, date_row) = dpi.clock_rows();
        let digit_top = {
            let g = font.glyph('0');
            (0..font.height).find(|&row| (0..g.ink_w).any(|c| g.ink[(row * g.ink_w + c) as usize])).unwrap_or(0)
        };
        let mut base = Framebuffer::new(shot.width, l.height, 0);
        for y in 0..l.height {
            for x in l.clock.0..=l.clock.1 {
                base.set(x, y, seven::background(&l, x, y));
            }
        }
        for (what, row, texts) in [("time", time_row, (0..60).map(|m| format!("3:{m:02} PM")).collect::<Vec<_>>()), ("date", date_row, vec!["11/25/2026".to_string()])] {
            let mut best = (usize::MAX, 0, 0, String::new());
            for text in &texts {
                let x = l.clock.0 + (l.clock.1 - l.clock.0 + 1 - (dpi.quarters() - 4) - font.measure(text)).div_euclid(2);
                for dy in -4..=4 {
                    for dx in -6..=6 {
                        let mut fb = base.clone();
                        font.draw(&mut fb, x + dx, row - digit_top + dy, text, 0xFFFF_FFFF);
                        let (y0, y1) = (row - 4, row + font.height);
                        let ne = (y0.max(0)..y1.min(l.height))
                            .flat_map(|y| (l.clock.0..=l.clock.1).map(move |x| (x, y)))
                            .filter(|&(x, y)| rgb(fb.get(x, y)) != rgb(shot.get(x, top + y)))
                            .count();
                        if ne < best.0 {
                            best = (ne, dx, dy, text.clone());
                        }
                    }
                }
            }
            println!("{} {what} {:?}: shift {},{} leaves {} differing", dpi.quarters() * 25, best.3, best.1, best.2, best.0);
        }
    }
}

/// Prints where the 200% desktop bar differs (3 pinned slots, 2 icons).
#[test]
#[ignore = "a probe: the 200% bar's differing pixels"]
fn probe_bar_200() {
    use bevel_core::seven::Dpi;
    let shot = capture("s200-desktop");
    let space = (10..300).find(|&c| seven::layout_at(Dpi::P200, shot.width, 3, 2, c).zone == 713).unwrap();
    let mut bar = bar_scene(vec![Slot::new(SlotKind::Pinned, None); 3], Orb::Normal, Press::Normal, Press::Normal);
    bar.clock_space = space;
    let l = seven::layout_at(Dpi::P200, shot.width, 3, 2, space);
    let mut fb = Framebuffer::new(shot.width, l.height, 0);
    seven::paint(&mut fb, &bar, &l, &bevel_core::text::stored("Tahoma", 19, false).unwrap());
    let out: Vec<String> = (0..l.height)
        .flat_map(|y| (0..shot.width).map(move |x| (x, y)))
        .filter(|&(x, y)| x > 107 && !(l.clock.0..=l.clock.1).contains(&x) && !l.slots.iter().any(|r| r.contains(x, y)) && !l.tray_icons.iter().any(|r| r.contains(x, y)))
        .filter(|&(x, y)| rgb(fb.get(x, y)) != rgb(shot.get(x, 696 + y)))
        .map(|(x, y)| format!("({x},{y}) {:06X}/{:06X}", rgb(fb.get(x, y)), rgb(shot.get(x, 696 + y))))
        .collect();
    println!("{} differ: {:?}", out.len(), out);
}

/// Prints the orb's differing pixels at 125% and 150% (mine, the capture's).
#[test]
#[ignore = "a probe: the orb's remaining pixels at 125% and 150%"]
fn probe_orb_dpi() {
    use bevel_core::seven::Dpi;
    for (name, dpi, top, zone, orb) in [("dpi125-desktop", Dpi::P125, 720, 825, Orb::Normal), ("dpi125-orb-hot", Dpi::P125, 720, 825, Orb::Hot), ("dpi150-orb-hot", Dpi::P150, 712, 781, Orb::Hot)] {
        let shot = capture(name);
        let space = (20..200).find(|&c| seven::layout_at(dpi, shot.width, 3, 2, c).zone == zone).unwrap();
        let mut bar = bar_scene(vec![], orb, Press::Normal, Press::Normal);
        bar.clock_space = space;
        let l = seven::layout_at(dpi, shot.width, 0, 2, space);
        let mut fb = Framebuffer::new(shot.width, l.height, 0);
        seven::paint(&mut fb, &bar, &l, &bevel_core::text::stored("Tahoma", 11, false).unwrap());
        let mut out = Vec::new();
        for y in 0..l.height {
            for x in 0..=dpi.left_zone_end() {
                if rgb(fb.get(x, y)) != rgb(shot.get(x, top + y)) {
                    out.push(format!("({x},{y}) {:06X}/{:06X}", rgb(fb.get(x, y)), rgb(shot.get(x, top + y))));
                }
            }
        }
        println!("{name}: {} differ: {:?}", out.len(), &out[..out.len().min(12)]);
    }
}

/// A full bar (brief 116, step 3) against the owner's captures of a bar filling up: for each
/// capture the count of slots (paged or not) and each slot's state (pinned, running or in front,
/// one to three windows) that fit it best, then counted by part: 0 differing pixels wanted. The
/// slot widths and places come from the rule alone (`seven::slot_widths`), so a wrong width shows
/// as differing frames.
#[test]
#[ignore = "reads the owner's private Windows 7 captures (BEVEL95_PRIVATE or private/)"]
fn seven_full_bar_matches_the_owners_pc() {
    let mut states = vec![Slot::new(SlotKind::Pinned, None)];
    for kind in [SlotKind::Running, SlotKind::Front] {
        for windows in 1..=3 {
            states.push(Slot { windows, ..Slot::new(kind, None) });
        }
    }
    let n = Press::Normal;
    // (capture, the page arrows' state if the bar pages, the orb caught mid-fade: the pointer had
    // just left it, its glow between normal and under the pointer; reported, not counted)
    let scenes = [
        ("task-bar-filling-15", n, false),
        ("task-bar-filling-16", n, true),
        ("task-bar-filling-17", n, true),
        ("task-bar-filling-18", n, true),
        ("task-bar-filling-19", n, true),
        ("task-bar-filling-20", n, false),
        ("task-bar-filling-21", n, true),
        ("task-bar-full", n, false),
    ];
    let mut wrong = Vec::new();
    for (name, pages, fading) in scenes {
        let shot = capture(name);
        let mut best: Option<(usize, String, Counts)> = None;
        // Two notification icons (the page arrows end at the zone 864 they give); 10 to 17 slots.
        for icons in [2usize] {
            for count in 10..=17usize {
                for paged in [false, true] {
                    let mut bar = bar_scene(vec![Slot::new(SlotKind::Pinned, None); count], Orb::Normal, n, n);
                    bar.tray_icons.resize(icons, Icon { width: 16, height: 16, pixels: vec![0; 256] });
                    bar.pages = pages;
                    let l = if paged { seven::layout_paged(shot.width, count, icons, 70) } else { seven::layout(shot.width, count, icons, 70) };
                    if !paged && l.pages.is_some() {
                        continue;
                    }
                    // Each slot's best state, slot by slot (the others as they are).
                    for i in 0..count {
                        let mut pick = (usize::MAX, 0);
                        for (k, s) in states.iter().enumerate() {
                            bar.slots[i] = s.clone();
                            let rows = compare_bar_in(&shot, 728, &bar, &l);
                            let differ: usize = rows.iter().filter(|(p, _)| p.ends_with(&format!(" x{}", l.slots[i].x))).map(|(_, r)| r.1).sum();
                            if differ < pick.0 {
                                pick = (differ, k);
                            }
                        }
                        bar.slots[i] = states[pick.1].clone();
                    }
                    // The orb as it fits best (the pointer was left over it in some captures).
                    let orb_differ = |bar: &SevenBar| compare_bar_in(&shot, 728, bar, &l).iter().filter(|(p, _)| p.starts_with("orb")).map(|(_, r)| r.1).sum::<usize>();
                    bar.orb = [Orb::Normal, Orb::Hot, Orb::Pressed, Orb::MenuOpen].into_iter().min_by_key(|&o| orb_differ(&SevenBar { orb: o, ..bar.clone() })).unwrap();
                    let rows = compare_bar_in(&shot, 728, &bar, &l);
                    let differ: usize = rows.values().map(|r| r.1).sum();
                    if best.as_ref().is_none_or(|b| differ < b.0) {
                        best = Some((differ, format!("{count} slots{}, {icons} icons", if paged { " paged" } else { "" }), rows));
                    }
                }
            }
        }
        let (_, what, rows) = best.unwrap();
        print_counts(&format!("{name} [{what}]{}", if fading { " (the orb mid-fade, not counted)" } else { "" }), &rows, &mut Vec::new());
        for (part, (_, ne, _)) in &rows {
            if *ne > 0 && !(fading && part.starts_with("orb")) && !part.contains("letters") {
                wrong.push(format!("{name} {part}: {ne} differ"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

use bevel_core::seven::Dpi;
use bevel_core::seven::menu::{self as sm, Hot, ProgramRow, RightEntry, SevenMenu};

/// The owner's right column (no Games line).
fn owners_right() -> Vec<RightEntry> {
    let item = |s: &str| RightEntry::Item(s.into());
    vec![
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
    ]
}

/// The owner's Start menu at a scale on the owner's 1024x768 screen above its bar (the bar's top:
/// 728, 720, 712, 704, 696): ten programs (the first with a submenu) as many as fit, the user
/// "User", shortened as Bevel95 shortens it (`seven::menu::fit`: at 175 and 200% Windows too left
/// out programs and the user tile).
const OWNERS_PROGRAMS: [&str; 10] = [
    "Getting Started",
    "Connect to a Projector",
    "Calculator",
    "Sticky Notes",
    "Snipping Tool",
    "Paint",
    "XPS Viewer",
    "Windows Fax and Scan",
    "Remote Desktop Connection",
    "Magnifier",
];

fn owners_menu_at(dpi: Dpi, hot: Option<Hot>, pressed: bool) -> SevenMenu {
    let room = 728 - 8 * (dpi.quarters() - 4);
    let (height, p, r, tile) = sm::fit(dpi, 10, &owners_right(), room);
    SevenMenu {
        programs: OWNERS_PROGRAMS[..p].iter().enumerate().map(|(k, n)| ProgramRow { name: (*n).into(), icon: None, submenu: k == 0 }).collect(),
        user: "User".into(),
        right: sm::trimmed(&owners_right(), r),
        hot,
        pressed,
        height,
        dpi,
        tile,
        ..Default::default()
    }
}

/// Paints `menu` and counts by part against the capture's menu, its top at `top`; the letters
/// (since brief 120 Windows 7's own) counted as parts of their own. Masked: the program pictures
/// (live pictures), the rounded corners (the desktop shows there), and at 200% the row of
/// the tenth right-column line (Windows shows it cut by the search band; Bevel95 leaves it out).
/// The user's picture inside its frame is counted apart (a stand-in shrunk by averaging).
fn compare_menu(shot: &Framebuffer, top: i32, menu: &SevenMenu) -> Counts {
    compare_menu_known(shot, top, menu, &[])
}

/// The owner's desktop at scale `q` captured without the menu (the same wallpaper as the menu's
/// captures at that scale): what the menu's see-through corners show (brief 125).
fn desktop_at(q: i32) -> Option<Framebuffer> {
    let name = match q {
        4 => "desktop",
        5 => "dpi125-desktop",
        6 => "dpi150-desktop",
        7 => "s175-desktop",
        8 => "s200-desktop",
        _ => return None,
    };
    Some(capture(name))
}

/// The menu painted over `under` at (0, `top`), or over black when it is not known; and whether it
/// was known: the desktop capture is what lies behind the menu in `shot` only where `shot` shows it
/// beside the menu's top (8 columns right of it over its first 6 rows, and the row above it when
/// there is one). Some captures have a window behind the menu (the s150 ones): there the corners
/// stay masked.
fn menu_over(shot: &Framebuffer, under: Option<&Framebuffer>, w: i32, h: i32, top: i32) -> (Framebuffer, bool) {
    let mut fb = Framebuffer::new(w, h, 0xFF00_0000);
    let Some(d) = under.filter(|d| d.width >= w + 9 && d.height >= top + h && (d.width, d.height) == (shot.width, shot.height)) else {
        return (fb, false);
    };
    let beside = (top..top + 6).all(|y| (w + 1..w + 9).all(|x| rgb(d.get(x, y)) == rgb(shot.get(x, y))));
    let above = top == 0 || (0..w).all(|x| rgb(d.get(x, top - 1)) == rgb(shot.get(x, top - 1)));
    if !(beside && above) {
        return (fb, false);
    }
    fb.blit_part(d, Rect::new(0, top, w, h), 0, 0);
    (fb, true)
}

/// `compare_menu` with places of a capture known to hold something else (the pointer's trace, a
/// state the menu does not draw), reported as `(rectangle, what)` and not counted. The rounded
/// corners are counted over the owner's desktop at the menu's scale (`desktop_at`; brief 125).
fn compare_menu_known(shot: &Framebuffer, top: i32, menu: &SevenMenu, known: &[(Rect, &str)]) -> Counts {
    compare_menu_over(shot, top, menu, known, desktop_at(menu.dpi.quarters()).as_ref())
}

/// `compare_menu_known` over `under` (None: the background is not known, the corners are masked).
fn compare_menu_over(shot: &Framebuffer, top: i32, menu: &SevenMenu, known: &[(Rect, &str)], under: Option<&Framebuffer>) -> Counts {
    let h = menu.height;
    let l = sm::layout(menu, top + h);
    let g = l.geo;
    let (mut fb, background_known) = menu_over(shot, under, g.width, h, top);
    let font = menu.dpi.letters(false);
    let px = menu.dpi.segoe_px();
    sm::paint(&mut fb, menu, &l);
    // Windows' own entry rows with every line (the masks for its letters).
    let full = sm::layout(&SevenMenu { right: owners_right(), ..menu.clone() }, top + h);
    let name_x = sm::PANE_X + 2 + sm::ROW_ICON_IN + g.icon + 6;
    // A line of letters: from its first column as wide as the stand-in's and three fifths more
    // (Segoe UI runs wider than Tahoma, and its ClearType fringes further), the rows of three
    // quarters of the letters' size above and below the row's middle (descenders, accents).
    let spread = |w: i32| w * 8 / 5 + 6;
    let letters = |x: i32, y: i32, x0: i32, r: Rect, s: &str| {
        let rows = px * 3 / 4 + 2;
        let mid = r.y + r.h / 2;
        (x0 - 2..x0 + spread(font.measure(s))).contains(&x) && (mid - rows..mid + rows).contains(&y)
    };
    let entry_names: Vec<String> = std::iter::once(menu.user.clone())
        .chain(owners_right().iter().filter_map(|e| match e {
            RightEntry::Item(s) => Some(s.clone()),
            RightEntry::Separator => None,
        }))
        .collect();
    let mut rows = Counts::new();
    let t = l.tile;
    let picture = Rect::new(t.x + t.w / 8, t.y + t.w / 8, t.w * 3 / 4, t.w * 3 / 4);
    for y in 0..h {
        for x in 0..g.width {
            let icon = l.program_icons.iter().any(|r| r.contains(x, y));
            let names = l.program_rows.iter().zip(&menu.programs).any(|(r, p)| letters(x, y, name_x, *r, &p.name));
            let entries = full.entry_rows.iter().zip(&entry_names).any(|(r, s)| letters(x, y, g.left_w + 15, *r, s));
            let all = letters(x, y, name_x - 2, Rect::new(0, l.all_rows.y, 0, g.all_h - 1), &menu.all_programs);
            let b = l.search_box;
            // (from the caret's column: some captures show it blinking at the box's left)
            let hint = letters(x, y, b.x + 5, b, &menu.search_hint) || (b.x + 4..b.x + 9).contains(&x) && (b.y + 1..b.bottom() - 1).contains(&y);
            let shut = letters(x, y, l.shut_down.x + 8, l.shut_down.inset(1, 2, 1, 1), &menu.shut_down);
            let tenth = menu.dpi == Dpi::P200 && full.entry_rows.last().is_some_and(|r| x >= g.left_w && (r.y..l.band_top).contains(&y));
            let corner = !(6..g.width - 6).contains(&x) && !(6..h - 2).contains(&y);
            let trace = known.iter().find(|(r, _)| r.contains(x, top + y)).map(|(_, what)| *what);
            let part = if let Some(what) = trace {
                what
            } else if corner {
                "rounded corners (over the desktop)"
            } else if names {
                "letters: program names"
            } else if entries {
                "letters: right column"
            } else if all {
                "letters: All Programs"
            } else if hint {
                "letters: search hint"
            } else if shut {
                "letters: Shut down"
            } else if picture.w > 0 && picture.contains(x, y) {
                "user picture (GDI+'s shrinking, reported)"
            } else if x < g.left_w {
                if y >= l.band_top {
                    if (b.x - 1..b.right() + 1).contains(&x) && (b.y - 1..b.bottom() + 1).contains(&y) { "search box" } else { "search band" }
                } else if y > l.line_row {
                    "All Programs"
                } else if !(sm::PANE_X..sm::PANE_X + g.pane_w).contains(&x) {
                    "left frame"
                } else {
                    "left pane"
                }
            } else if l.shut_down.contains(x, y) || l.shut_down_arrow.contains(x, y) {
                "Shut down"
            } else if y >= l.band_top {
                "right bottom"
            } else if t.contains(x, y) {
                "user tile"
            } else {
                "right column"
            };
            let masked = icon || tenth || (corner && !background_known);
            let equal = rgb(fb.get(x, y)) == rgb(shot.get(x, top + y));
            if !masked && !equal && std::env::var_os("DIFFS").is_some_and(|v| v.to_string_lossy() == part || v == "all") {
                println!("    {part} differ at {x},{y}: mine {:06X} shot {:06X}", rgb(fb.get(x, y)), rgb(shot.get(x, top + y)));
            }
            count(&mut rows, part, masked, equal);
        }
    }
    rows
}

/// Where Windows 7 puts each line of the menu's letters: per scale, the shift (from where
/// `seven::menu::paint` draws it) that makes the line's box equal the capture's best.
#[test]
#[ignore = "a probe: the letters' places in the menu"]
fn probe_menu_letters() {
    for (q, name, top) in [(4, "startmenu", 252), (5, "dpi125-startmenu", 144), (6, "dpi150-startmenu", 34), (7, "s175-startmenu", 0), (8, "s200-startmenu", 0)] {
        let dpi = Dpi::from_quarters(q).unwrap();
        let shot = capture(name);
        let menu = owners_menu_at(dpi, None, false);
        let h = menu.height;
        let l = sm::layout(&menu, top + h);
        // The menu with no letters, then each line alone at a shift.
        let blank = SevenMenu {
            programs: menu.programs.iter().map(|p| ProgramRow { name: String::new(), ..p.clone() }).collect(),
            user: String::new(),
            right: menu.right.iter().map(|e| match e { RightEntry::Item(_) => RightEntry::Item(String::new()), s => s.clone() }).collect(),
            all_programs: String::new(),
            search_hint: String::new(),
            shut_down: String::new(),
            ..menu.clone()
        };
        let mut base = Framebuffer::new(l.geo.width, h, 0);
        sm::paint(&mut base, &blank, &l);
        let mut full = Framebuffer::new(l.geo.width, h, 0);
        sm::paint(&mut full, &menu, &l);
        // Each line's box: where full and base differ, grown by 6.
        let lines: Vec<(&str, Rect)> = vec![
            ("program 0", l.program_rows[0]),
            ("program 2", l.program_rows[2]),
            ("All Programs", l.all_rows),
            ("hint", l.search_box),
            ("User", l.entry_rows[0]),
            ("Documents", l.entry_rows[1]),
            ("Shut down", l.shut_down),
        ];
        for (what, r) in lines {
            let ink: Vec<(i32, i32)> = (r.y..r.bottom()).flat_map(|y| (r.x.max(0)..r.right()).map(move |x| (x, y))).filter(|&(x, y)| full.get(x, y) != base.get(x, y)).collect();
            if ink.is_empty() {
                continue;
            }
            let (x0, x1) = (ink.iter().map(|p| p.0).min().unwrap() - 8, ink.iter().map(|p| p.0).max().unwrap() + 8);
            let (y0, y1) = (ink.iter().map(|p| p.1).min().unwrap() - 6, ink.iter().map(|p| p.1).max().unwrap() + 6);
            let mut best = (usize::MAX, 0, 0);
            for dy in -5..=5 {
                for dx in -6..=6 {
                    let mut ne = 0;
                    for y in y0..=y1 {
                        for x in x0..=x1 {
                            let (sx, sy) = (x - dx, y - dy);
                            let mine = if (r.x..r.right()).contains(&sx) && (r.y..r.bottom()).contains(&sy) && full.get(sx, sy) != base.get(sx, sy) { full.get(sx, sy) } else { base.get(x, y) };
                            if rgb(mine) != rgb(shot.get(x, top + y)) {
                                ne += 1;
                            }
                        }
                    }
                    best = best.min((ne, dx, dy));
                }
            }
            println!("{} {what}: shift {},{} leaves {} differing", q * 25, best.1, best.2, best.0);
        }
    }
}

/// The Start menu at every scale against the owner's captures (brief 119): 100% as it opens, with
/// a program, All Programs, a right entry under the pointer and Shut down's states; 125, 150, 175
/// and 200% as it opens, with a program (Calculator) and a right entry (Documents) under the
/// pointer. Every part outside the masks (`compare_menu`) is counted: 0 differing wanted. Reported
/// only, not counted: the user's picture (a stand-in), Shut down's arrow under the pointer (the
/// capture's pointer left in it), the right entry with the user's name under the pointer at 100%
/// (Windows also shows that entry's picture in the tile: not done).
#[test]
#[ignore = "reads the owner's private Windows 7 captures (BEVEL95_PRIVATE or private/)"]
fn seven_menu_matches_the_owners_pc() {
    let mut wrong = Vec::new();
    let mut known = Vec::new();
    let top_of = |q: i32| match q {
        4 => 252,
        5 => 144,
        6 => 34,
        _ => 0,
    };
    let cases: Vec<(i32, &str, Option<Hot>, bool)> = vec![
        (4, "startmenu", None, false),
        (4, "sm-shutdown-hot", Some(Hot::ShutDown), false),
        (4, "sm-shutdown-pressed", Some(Hot::ShutDown), true),
        (4, "sm-left-hot-calculator", Some(Hot::Program(2)), false),
        (4, "sm-allprograms-hot", Some(Hot::AllPrograms), false),
        (4, "sm-right-hot-documents", Some(Hot::Right(1)), false),
        (5, "dpi125-startmenu", None, false),
        (5, "s125-sm-left-hot", Some(Hot::Program(2)), false),
        (5, "s125-sm-right-hot", Some(Hot::Right(1)), false),
        (6, "dpi150-startmenu", None, false),
        (6, "s150-sm-left-hot", Some(Hot::Program(2)), false),
        (6, "s150-sm-right-hot", Some(Hot::Right(1)), false),
        (7, "s175-startmenu", None, false),
        (7, "s175-sm-left-hot", Some(Hot::Program(2)), false),
        (7, "s175-sm-right-hot", Some(Hot::Right(1)), false),
        (8, "s200-startmenu", None, false),
        (8, "s200-sm-left-hot", Some(Hot::Program(2)), false),
        (8, "s200-sm-right-hot", Some(Hot::Right(1)), false),
    ];
    for (q, name, hot, pressed) in cases {
        let dpi = Dpi::from_quarters(q).unwrap();
        // Known in four captures: the pointer's trace left by taking it out (the right entry under the
        // pointer at 150, 175 and 200%), and
        // the search box's inner corners while Shut down is pressed (its focus shown otherwise:
        // the menu draws no such state).
        let places: Vec<(Rect, &str)> = match name {
            "s150-sm-right-hot" => vec![(Rect::new(452, 252, 14, 26), "the pointer's trace (reported)")],
            "s175-sm-right-hot" => vec![(Rect::new(520, 110, 14, 28), "the pointer's trace (reported)")],
            "s200-sm-right-hot" => vec![(Rect::new(593, 122, 14, 30), "the pointer's trace (reported)")],
            "sm-shutdown-pressed" => vec![(Rect::new(21, 686, 2, 22), "search box, Shut down pressed (reported)"), (Rect::new(241, 686, 2, 22), "search box, Shut down pressed (reported)")],
            _ => Vec::new(),
        };
        let mut menu = owners_menu_at(dpi, hot, pressed);
        if name == "s150-sm-right-hot" {
            // That capture's tenth program was Notepad.
            if let Some(p) = menu.programs.get_mut(9) {
                p.name = "Notepad".into();
            }
        }
        let rows = compare_menu_known(&capture(name), top_of(q), &menu, &places);
        let (counted, reported): (Counts, Counts) = rows.into_iter().partition(|(part, _)| !part.contains("reported"));
        print_counts(&format!("{} {name}", q * 25), &counted, &mut wrong);
        print_counts(&format!("{} {name}", q * 25), &reported, &mut known);
    }
    for (name, hot) in [("sm-shutdown-arrow-hot (the pointer left in)", Hot::ShutDownArrow), ("sm-right-hot-user (the tile's picture)", Hot::Right(0))] {
        let file = name.split(' ').next().unwrap();
        let rows = compare_menu(&capture(file), 252, &owners_menu_at(Dpi::P100, Some(hot), false));
        print_counts(&format!("100 {name}, reported"), &rows, &mut known);
    }
    // The other height at 100%: the published screenshot's 485-row menu (nine programs and a Games
    // line), only to prove the stretching rule (its pictures are not used).
    let shot = read_png(&private().join("probes").join("win7").join("shots").join("betawiki").join("7601-ThemeBasic.png"));
    let item = |s: &str| RightEntry::Item(s.into());
    let other = SevenMenu {
        programs: (0..9).map(|k| ProgramRow { name: format!("P{k}"), icon: None, submenu: k == 0 }).collect(),
        user: "User".into(),
        right: vec![item("Documents"), item("Pictures"), item("Music"), RightEntry::Separator, item("Games"), item("Computer"), RightEntry::Separator, item("Control Panel"), item("Devices and Printers"), item("Default Programs"), item("Help and Support")],
        height: 485,
        ..Default::default()
    };
    // (its desktop is not known: the corners stay masked there)
    let rows = compare_menu_over(&shot, 860 - 485, &other, &[], None);
    print_counts("the screenshot at 485 rows (the frame and gradients only count)", &rows, &mut Vec::new());
    println!("reported, not counted: {known:?}");
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}
/// The owner's All Programs (Windows 7 Professional's own): ten programs and four folders, and
/// with Accessories open its 16 programs and 4 folders.
fn owners_list(accessories: bool) -> sm::List {
    let row = |name: &str, depth: i32, folder: bool| sm::ListRow { name: name.into(), icon: None, depth, folder, path: Vec::new(), item: None };
    let mut rows: Vec<sm::ListRow> = [
        "Default Programs",
        "Desktop Gadget Gallery",
        "Internet Explorer",
        "Windows Anytime Upgrade",
        "Windows DVD Maker",
        "Windows Fax and Scan",
        "Windows Media Center",
        "Windows Media Player",
        "Windows Update",
        "XPS Viewer",
    ]
    .iter()
    .map(|n| row(n, 0, false))
    .collect();
    rows.push(row("Accessories", 0, true));
    if accessories {
        for n in [
            "Calculator",
            "Command Prompt",
            "Connect to a Network Projector",
            "Connect to a Projector",
            "Getting Started",
            "Math Input Panel",
            "Notepad",
            "Paint",
            "Remote Desktop Connection",
            "Run",
            "Snipping Tool",
            "Sound Recorder",
            "Sticky Notes",
            "Sync Center",
            "Windows Explorer",
            "WordPad",
        ] {
            rows.push(row(n, 1, false));
        }
        for n in ["Ease of Access", "System Tools", "Tablet PC", "Windows PowerShell"] {
            rows.push(row(n, 1, true));
        }
    }
    for n in ["Games", "Maintenance", "Startup"] {
        rows.push(row(n, 0, true));
    }
    sm::List { top: if accessories { 10 } else { 0 }, rows, open: Vec::new() }
}

/// Paints the owner's menu with All Programs open in place and counts the left part (above the
/// search band) by part against the capture: the rows (their pictures masked: live pictures),
/// their letters, the scroll bar, Back's row and its letters.
fn compare_all_programs(shot: &Framebuffer, top: i32, menu: &SevenMenu) -> Counts {
    let h = menu.height;
    let l = sm::layout(menu, top + h);
    let g = l.geo;
    // (over the owner's desktop: the rounded corners counted, brief 125)
    let (mut fb, background_known) = menu_over(shot, desktop_at(menu.dpi.quarters()).as_ref(), g.width, h, top);
    sm::paint(&mut fb, menu, &l);
    let font = menu.dpi.letters(false);
    let px = menu.dpi.segoe_px();
    let list = menu.list.as_ref().unwrap();
    let name_x = sm::PANE_X + 2 + sm::ROW_ICON_IN + g.icon + 6;
    let mut rows = Counts::new();
    for y in 0..l.band_top {
        for x in 0..g.left_w {
            // (a live picture's own extent: its box and a pixel round it)
            let icon = l.list_icons.iter().any(|r| r.inset(-1, -1, -1, -1).contains(x, y));
            let in_row = l.list_rows.iter().zip(&l.list_icons).find(|((_, r), _)| (r.y..r.y + g.list_pitch).contains(&y) && y < l.list_area.bottom());
            let letters = in_row.is_some_and(|((i, _), b)| {
                let w = font.measure(&list.rows[*i].name);
                (b.right()..b.right() + 8 + w * 6 / 5).contains(&x)
            });
            let back_letters = y > l.line_row && (name_x - 4..name_x + 8 + font.measure(&menu.back) * 6 / 5).contains(&x) && ((l.all_rows.y + g.all_h / 2 - px)..(l.all_rows.y + g.all_h / 2 + px)).contains(&y);
            let corner = !(6..g.width - 6).contains(&x) && y < 6;
            let part = if corner {
                "rounded corners (over the desktop)"
            } else if l.scroll.is_some_and(|s| s.bar.contains(x, y)) {
                "scroll bar"
            } else if letters {
                "letters: list"
            } else if back_letters {
                "letters: Back"
            } else if y > l.line_row {
                "Back"
            } else if l.list_area.contains(x, y) {
                "list"
            } else {
                "left frame"
            };
            let masked = icon || (corner && !background_known);
            let equal = rgb(fb.get(x, y)) == rgb(shot.get(x, top + y));
            if !masked && !equal && std::env::var_os("DIFFS").is_some_and(|v| v.to_string_lossy() == part || v == "all") {
                println!("    {part} differ at {x},{y}: mine {:06X} shot {:06X}", rgb(fb.get(x, y)), rgb(shot.get(x, top + y)));
            }
            count(&mut rows, part, masked, equal);
        }
    }
    rows
}

/// All Programs opened in place (brief 120) against the owner's captures: at 100% as it opens and
/// with Accessories open (scrolled, the scroll bar showing), and as it opens at 125..200%. The
/// letters are reported, everything else counted: 0 differing wanted.
#[test]
#[ignore = "reads the owner's private Windows 7 captures (BEVEL95_PRIVATE or private/)"]
fn seven_all_programs_match_the_owners_pc() {
    let mut wrong = Vec::new();
    let mut letters = Vec::new();
    for (q, name, top, accessories) in [
        (4, "sm-allprograms", 252, false),
        (4, "sm-allprograms-accessories", 252, true),
        (5, "s125-sm-allprograms", 144, false),
        (6, "s150-sm-allprograms", 34, false),
        (7, "s175-sm-allprograms", 0, false),
        (8, "s200-sm-allprograms", 0, false),
    ] {
        let dpi = Dpi::from_quarters(q).unwrap();
        let mut menu = owners_menu_at(dpi, None, false);
        menu.programs.clear();
        menu.list = Some(owners_list(accessories));
        let rows = compare_all_programs(&capture(name), top, &menu);
        let (counted, reported): (Counts, Counts) = rows.into_iter().partition(|(part, _)| !part.contains("letters"));
        print_counts(&format!("{} {name}", q * 25), &counted, &mut wrong);
        print_counts(&format!("{} {name}", q * 25), &reported, &mut letters);
    }
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

/// The bar's own menu on the owner's Windows 7 (brief 120): Toolbars, the window arrangements,
/// Start Task Manager, Lock the taskbar (ticked), Properties; `off` the entries shown unavailable.
fn owners_bar_menu(off: &[usize]) -> bevel_core::paint::Menu {
    use bevel_core::paint::{Mark, Menu, MenuEntry};
    let mut entries = vec![
        MenuEntry::submenu("Toolbars", None),
        MenuEntry::separator(),
        MenuEntry::item("Cascade windows", None),
        MenuEntry::item("Show windows stacked", None),
        MenuEntry::item("Show windows side by side", None),
        MenuEntry::item("Show the desktop", None),
        MenuEntry::separator(),
        MenuEntry::item("Start Task Manager", None),
        MenuEntry::separator(),
        MenuEntry::item("Lock the taskbar", None),
        MenuEntry::item("Properties", None),
    ];
    entries[9].mark = Some(Mark::Check);
    for &i in off {
        entries[i].disabled = true;
    }
    Menu::new(entries)
}

/// Counts `fb` (drawn at `at` on the screen) against `shot` by part, each pixel's part from
/// `part_of` (`None`: masked).
fn count_parts(fb: &Framebuffer, shot: &Framebuffer, at: (i32, i32), part_of: impl Fn(i32, i32) -> Option<&'static str>) -> Counts {
    let mut rows = Counts::new();
    for y in 0..fb.height {
        for x in 0..fb.width {
            let part = part_of(x, y);
            let equal = rgb(fb.get(x, y)) == rgb(shot.get(at.0 + x, at.1 + y));
            if let Some(p) = part
                && !equal
                && std::env::var_os("DIFFS").is_some_and(|v| v.to_string_lossy() == p || v == "all")
            {
                println!("    {p} differ at {x},{y}: mine {:06X} shot {:06X}", rgb(fb.get(x, y)), rgb(shot.get(at.0 + x, at.1 + y)));
            }
            count(&mut rows, part.unwrap_or("masked"), part.is_none(), equal);
        }
    }
    rows
}

/// Windows 7's own popup menu, its list of a stack's windows and its tooltip (brief 120) against
/// the owner's captures: the bar's menu at 100..200%, the list of the Explorer stack's three
/// windows at 100% (as it opens and with its last entry under the pointer), the clock's tooltip at
/// 100%. The letters are reported apart; everything else counted (0 differing wanted).
#[test]
#[ignore = "reads the owner's private Windows 7 captures (BEVEL95_PRIVATE or private/)"]
fn seven_popups_match_the_owners_pc() {
    use bevel_core::paint::EntryKind;
    use bevel_core::seven::popup;
    let mut wrong = Vec::new();
    let mut letters = Vec::new();
    for (q, name, top, off) in [
        (4, "taskbar-menu", 542, vec![]),
        (5, "s125-taskbar-menu", 522, vec![2, 3, 4]),
        (6, "s150-taskbar-menu", 494, vec![2, 3, 4]),
        (7, "s175-taskbar-menu", 450, vec![2, 3, 4]),
        (8, "s200-taskbar-menu", 430, vec![2, 3, 4]),
    ] {
        let dpi = Dpi::from_quarters(q).unwrap();
        let menu = owners_bar_menu(&off);
        let l = popup::layout(&menu, dpi);
        let mut fb = Framebuffer::new(l.width, l.height, 0);
        popup::paint(&mut fb, &menu, &l, dpi);
        let g = popup::Geo::of(dpi);
        let font = dpi.letters(false);
        let rows = count_parts(&fb, &capture(name), (600, top), |x, y| {
            let i = l.rects.iter().position(|r| r.contains(x, y));
            let e = i.map(|i| &menu.entries[i]);
            if e.is_some_and(|e| e.kind != EntryKind::Separator && (g.text_x - 2..g.text_x + font.measure(&e.label) * 6 / 5 + 6).contains(&x)) {
                return Some("letters: menu");
            }
            Some(match e.map(|e| e.kind) {
                Some(EntryKind::Separator) => "separators",
                Some(EntryKind::Submenu) if x >= l.width - 24 => "submenu arrow",
                Some(_) if x < g.border + g.gutter && e.is_some_and(|e| e.mark.is_some()) => "check",
                Some(_) => "entries",
                None => "border",
            })
        });
        let (counted, reported): (Counts, Counts) = rows.into_iter().partition(|(part, _)| !part.contains("letters"));
        print_counts(&format!("{} {name} ({}x{})", q * 25, l.width, l.height), &counted, &mut wrong);
        print_counts(&format!("{} {name}", q * 25), &reported, &mut letters);
    }
    // The list of the Explorer stack's windows (pictures masked: live ones).
    for (name, hot) in [("task-three-list", None), ("task-three-list-hot-raw", Some(2))] {
        let dpi = Dpi::P100;
        let mut menu = bevel_core::paint::Menu::new(["Libraries", "Computer", "Computer"].iter().map(|n| bevel_core::paint::MenuEntry::item(n, None)).collect());
        menu.hover = hot;
        let l = popup::list_layout(&menu, dpi);
        let mut fb = Framebuffer::new(l.width, l.height, 0);
        popup::list_paint(&mut fb, &menu, &l, dpi);
        let g = popup::ListGeo::of(dpi);
        let font = dpi.letters(false);
        let at = (79, 728 - l.height);
        let rows = count_parts(&fb, &capture(name), at, |x, y| {
            let i = l.rects.iter().position(|r| (r.y..r.y + g.pitch).contains(&y) && (r.x..r.right()).contains(&x));
            let Some(i) = i else { return Some("list face") };
            let r = l.rects[i];
            let icon_x = r.x + g.icon_x;
            let row = Rect::new(r.x, r.y, r.w, g.pitch);
            if (icon_x - 1..icon_x + g.icon + 1).contains(&x) && (row.y + (row.h - g.icon) / 2 - 1..row.y + (row.h + g.icon) / 2 + 1).contains(&y) {
                return None;
            }
            // The pointer and Windows' close button over the entry under the pointer (not drawn).
            if hot == Some(i) && (x >= r.right() - 24 || (70..95).contains(&x)) {
                return Some("pointer, close button (reported)");
            }
            let tx = icon_x + g.icon + g.gap;
            if (tx - 2..tx + font.measure(&menu.entries[i].label) * 6 / 5 + 6).contains(&x) {
                return Some("letters: list");
            }
            Some("list entries")
        });
        let (counted, reported): (Counts, Counts) = rows.into_iter().partition(|(part, _)| !part.contains("letters") && !part.contains("reported"));
        print_counts(&format!("100 {name} ({}x{} at {at:?})", l.width, l.height), &counted, &mut wrong);
        print_counts(&format!("100 {name}"), &reported, &mut letters);
    }
    // The clock's tooltip.
    let text = "Wednesday, November 25, 2026";
    let (w, h) = popup::tooltip_size(Dpi::P100, text);
    let at = (1024 - w, 728 - h);
    // Its corners see-through since brief 125, as the bar's tooltip window shows them (`tip.rs`):
    // the picture's wholly see-through pixels (found by painting over black and white) show the
    // owner's desktop, its soft edge stands over white.
    let paint_over = |back: u32| {
        let mut fb = Framebuffer::new(w, h, back);
        popup::tooltip_paint(&mut fb, Dpi::P100, text, back);
        fb
    };
    let white = paint_over(0xFFFF_FFFF);
    let cover = bevel_core::fb::coverage(&paint_over(0xFF00_0000), &white);
    let desktop = capture("desktop");
    let mut fb = white.clone();
    for y in 0..h {
        for x in 0..w {
            if cover[(y * w + x) as usize] == 0 {
                fb.set(x, y, desktop.get(at.0 + x, at.1 + y));
            }
        }
    }
    let shot = capture("tray-clock-tooltip");
    // A corner counts where the capture shows the desktop just outside it: the 4 pixels of the row
    // above (or below) it and, inside the screen, the column beside it over those rows. On the
    // tooltip's left a window of Windows' lay behind it, under it the bar (not the desktop
    // capture's): those corners are masked.
    let same = |x: i32, y: i32| (0..shot.width).contains(&x) && (0..shot.height).contains(&y) && rgb(desktop.get(x, y)) == rgb(shot.get(x, y));
    let corner_known = |left: bool, top: bool| {
        let xs = if left { at.0..at.0 + 4 } else { at.0 + w - 4..at.0 + w };
        let row = if top { at.1 - 1 } else { at.1 + h };
        let ys = if top { at.1..at.1 + 4 } else { at.1 + h - 4..at.1 + h };
        let side = if left { at.0 - 1 } else { at.0 + w };
        xs.clone().all(|x| same(x, row)) && (!(0..shot.width).contains(&side) || ys.clone().all(|y| same(side, y)))
    };
    let known = [[corner_known(true, true), corner_known(true, false)], [corner_known(false, true), corner_known(false, false)]];
    let rows = count_parts(&fb, &shot, at, |x, y| {
        // (the rounded corners: see-through over the owner's desktop there)
        if (x < 4 || x >= w - 4) && (y < 4 || y >= h - 4) {
            known[usize::from(x >= 4)][usize::from(y >= 4)].then_some("tooltip corners (over the desktop)")
        } else if (5..w - 5).contains(&x) && (3..h - 3).contains(&y) {
            Some("letters: tooltip")
        } else {
            Some("tooltip face")
        }
    });
    let (counted, reported): (Counts, Counts) = rows.into_iter().partition(|(part, _)| !part.contains("letters"));
    print_counts(&format!("100 tray-clock-tooltip ({w}x{h} at {at:?})"), &counted, &mut wrong);
    print_counts("100 tray-clock-tooltip", &reported, &mut letters);
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

/// The shift of the letters (`full` less `base`) that leaves the fewest differing pixels against
/// `shot` (the pictures drawn at `at`), with how many.
fn best_shift(full: &Framebuffer, base: &Framebuffer, shot: &Framebuffer, at: (i32, i32), skip: impl Fn(i32, i32) -> bool) -> (usize, i32, i32) {
    let mut best = (usize::MAX, 0, 0);
    for dy in -4..=4 {
        for dx in -4..=4 {
            let mut ne = 0;
            for y in 0..full.height {
                for x in 0..full.width {
                    if skip(x, y) {
                        continue;
                    }
                    let (sx, sy) = (x - dx, y - dy);
                    let inside = (0..full.width).contains(&sx) && (0..full.height).contains(&sy);
                    let mine = if inside && full.get(sx, sy) != base.get(sx, sy) { full.get(sx, sy) } else { base.get(x, y) };
                    if rgb(mine) != rgb(shot.get(at.0 + x, at.1 + y)) {
                        ne += 1;
                    }
                }
            }
            best = best.min((ne, dx, dy));
        }
    }
    best
}

/// Where Windows 7 puts the letters of its popup menu, its list and its tooltip: the shift from
/// where `seven::popup` draws them, per scale.
#[test]
#[ignore = "a probe: the popup letters' places"]
fn probe_popup_letters() {
    use bevel_core::seven::popup;
    for (q, name, top, off) in [(4, "taskbar-menu", 542, vec![]), (5, "s125-taskbar-menu", 522, vec![]), (6, "s150-taskbar-menu", 494, vec![2, 3, 4]), (7, "s175-taskbar-menu", 450, vec![2, 3, 4]), (8, "s200-taskbar-menu", 430, vec![2, 3, 4])] {
        let dpi = Dpi::from_quarters(q).unwrap();
        let menu = owners_bar_menu(&off);
        let mut blank = menu.clone();
        for e in &mut blank.entries {
            e.label = String::new();
        }
        let l = popup::layout(&menu, dpi);
        let (mut full, mut base) = (Framebuffer::new(l.width, l.height, 0), Framebuffer::new(l.width, l.height, 0));
        popup::paint(&mut full, &menu, &l, dpi);
        popup::paint(&mut base, &blank, &l, dpi);
        let (n, dx, dy) = best_shift(&full, &base, &capture(name), (600, top), |_, _| false);
        println!("{} menu: shift {dx},{dy} leaves {n}", q * 25);
    }
    let dpi = Dpi::P100;
    let menu = bevel_core::paint::Menu::new(["Libraries", "Computer", "Computer"].iter().map(|n| bevel_core::paint::MenuEntry::item(n, None)).collect());
    let mut blank = menu.clone();
    for e in &mut blank.entries {
        e.label = String::new();
    }
    let l = popup::list_layout(&menu, dpi);
    let (mut full, mut base) = (Framebuffer::new(l.width, l.height, 0), Framebuffer::new(l.width, l.height, 0));
    popup::list_paint(&mut full, &menu, &l, dpi);
    popup::list_paint(&mut base, &blank, &l, dpi);
    let g = popup::ListGeo::of(dpi);
    let (n, dx, dy) = best_shift(&full, &base, &capture("task-three-list"), (79, 728 - l.height), |x, _| x < l.rects[0].x + g.icon_x + g.icon + 1);
    println!("100 list: shift {dx},{dy} leaves {n}");
    let text = "Wednesday, November 25, 2026";
    let (w, h) = popup::tooltip_size(dpi, text);
    let (mut full, mut base) = (Framebuffer::new(w, h, 0), Framebuffer::new(w, h, 0));
    popup::tooltip_paint(&mut full, dpi, text, 0xFF00_0000);
    popup::tooltip_paint(&mut base, dpi, "", 0xFF00_0000);
    let (n, dx, dy) = best_shift(&full, &base, &capture("tray-clock-tooltip"), (1024 - w, 728 - h), |x, y| (x < 4 || x >= w - 4) && (y < 4 || y >= h - 4));
    println!("100 tooltip: shift {dx},{dy} leaves {n}");
}

/// The widths of the bar's menu's longest line in Windows 7's letters at each scale (a probe for
/// the popup menus' width rule).
#[test]
#[ignore = "a probe: the popup menu's widths"]
fn probe_popup_widths() {
    for q in 4..=8 {
        let dpi = Dpi::from_quarters(q).unwrap();
        let f = dpi.letters(false);
        println!("{} px {}: side by side {} toolbars {} lock {}", q * 25, dpi.segoe_px(), f.measure("Show windows side by side"), f.measure("Toolbars"), f.measure("Lock the taskbar"));
    }
}

/// Brief 120, step 5: does any theme picture make the Start menu's search box? Each candidate
/// (SearchBox 864/865, Edit 528..532), each of its states, laid as a nine-grid with its sizing
/// margins over the box with its light ring and over the box alone, on the menu's own band, counted
/// against the capture at 100% outside the hint and the magnifier.
#[test]
#[ignore = "a probe: the search box from theme pictures"]
fn probe_search_box_pictures() {
    let shot = capture("startmenu");
    let menu = owners_menu_at(Dpi::P100, None, false);
    let l = sm::layout(&menu, 252 + menu.height);
    let g = l.geo;
    let b = l.search_box;
    let ring = Rect::new(b.x - 1, b.y - 1, b.w + 2, b.h + 2);
    for (id, margins) in [(864u32, (3, 5, 5, 5)), (865, (3, 5, 5, 5)), (529, (2, 2, 2, 2)), (530, (2, 2, 2, 2)), (531, (2, 2, 2, 2)), (532, (2, 2, 2, 2))] {
        let pic = theme_image(id);
        let states = if id >= 864 { 4 } else { 1 };
        let sh = pic.height / states;
        for state in 0..states {
            for (what, r) in [("with the ring", ring), ("the box", b)] {
                let mut differ = 0;
                let mut total = 0;
                for y in ring.y..ring.bottom() {
                    for x in ring.x..ring.right() {
                        // the border only: two columns and rows in from the ring's edges
                        let edge = x < ring.x + 3 || x >= ring.right() - 3 || y < ring.y + 3 || y >= ring.bottom() - 3;
                        if !edge {
                            continue;
                        }
                        let mut p = sm::background(&g, x, y, menu.height);
                        if r.contains(x, y) {
                            let sx = sm::col_of(x - r.x, r.w, pic.width, margins.0, margins.1);
                            let sy = state * sh + sm::row_of(y - r.y, r.h, sh, margins.2, margins.3);
                            p = over_premultiplied(p, pic.get(sx, sy));
                        }
                        total += 1;
                        differ += usize::from(rgb(p) != rgb(shot.get(x, 252 + y)));
                    }
                }
                println!("{id} state {state} {what}: {differ} of {total} border pixels differ");
            }
        }
    }
}

/// A sheet for the owner: pictures side by side, each a part of a picture enlarged `zoom` times
/// (nearest neighbour), each with a plain caption above it.
struct Sheet {
    fb: Framebuffer,
    x: i32,
}

impl Sheet {
    fn new(w: i32, h: i32, title: &str) -> Sheet {
        let mut fb = Framebuffer::new(w, h, 0xFFFF_FFFF);
        let font = bevel_core::text::stored("Tahoma", 11, true).unwrap();
        font.draw(&mut fb, 10, 6, title, 0xFF00_0000);
        Sheet { fb, x: 10 }
    }

    /// Adds `r` of `src` enlarged `zoom` times at the next place from the left, its caption above.
    fn add(&mut self, src: &Framebuffer, r: Rect, zoom: i32, caption: &str) {
        let font = bevel_core::text::stored("Tahoma", 11, false).unwrap();
        font.draw(&mut self.fb, self.x, 28, caption, 0xFF00_0000);
        for y in 0..r.h * zoom {
            for x in 0..r.w * zoom {
                self.fb.set(self.x + x, 46 + y, 0xFF00_0000 | src.get(r.x + x / zoom, r.y + y / zoom));
            }
        }
        self.x += r.w * zoom + 20;
    }

    fn save(&self, name: &str) {
        let dir = private().join("probes").join("win7-pc").join("for-owner");
        std::fs::create_dir_all(&dir).unwrap();
        write_png(&dir.join(name), &self.fb, 1);
        println!("wrote {name} ({}x{})", self.fb.width, self.fb.height);
    }
}

/// Paints the owner's Start menu as Bevel95 draws it at `dpi` (`f` changes it first).
fn bevel_menu(dpi: Dpi, f: impl FnOnce(&mut SevenMenu)) -> Framebuffer {
    let mut menu = owners_menu_at(dpi, None, false);
    f(&mut menu);
    let l = sm::layout(&menu, 768);
    let mut fb = Framebuffer::new(l.geo.width, menu.height, 0xFF00_0000);
    sm::paint(&mut fb, &menu, &l);
    fb
}

/// Brief 120: the pictures for the owner in `private/probes/win7-pc/for-owner` (01-.. in viewing
/// order): each one thing, Windows 7's capture beside Bevel95's, details enlarged.
#[test]
#[ignore = "writes pictures for the owner into the private folder"]
fn make_owner_pictures() {
    use bevel_core::seven::popup;
    // 01: the letters at 1.5: the stand-in of before, Bevel95's Windows 7 letters now, the capture.
    {
        let dpi = Dpi::P150;
        let shot = capture("dpi150-startmenu");
        let now = bevel_menu(dpi, |_| {});
        let mut before = bevel_menu(dpi, |m| m.programs.iter_mut().for_each(|p| p.name.clear()));
        let menu = owners_menu_at(dpi, None, false);
        let l = sm::layout(&menu, 768);
        let tahoma = bevel_core::text::stored("Tahoma", dpi.letters_px(), false).unwrap();
        let name_x = sm::PANE_X + 2 + sm::ROW_ICON_IN + l.geo.icon + 6;
        for (p, r) in menu.programs.iter().zip(&l.program_rows) {
            tahoma.draw(&mut before, name_x, r.y + (r.h - tahoma.height) / 2, &p.name, sm::PANE_TEXT);
        }
        let mut shot_menu = Framebuffer::new(now.width, now.height, 0);
        for y in 0..now.height {
            for x in 0..now.width {
                shot_menu.set(x, y, shot.get(x, 34 + y));
            }
        }
        let part = Rect::new(60, 10, 260, 170);
        let mut s = Sheet::new(3 * (3 * 260 + 20) + 20, 46 + 3 * 170 + 10, "1. The letters at size 1.5, enlarged 3 times (program names in the Start menu)");
        s.add(&before, part, 3, "Before: the Tahoma stand-in");
        s.add(&now, part, 3, "Now: Windows 7's own Segoe UI with ClearType");
        s.add(&shot_menu, part, 3, "Your Windows 7 (capture)");
        s.save("01-letters-150.png");
    }
    // 02, 03: All Programs opened in place, at 100% with Accessories open and at 150%.
    for (n, q, name, top, accessories) in [(2, 4, "sm-allprograms-accessories", 252, true), (3, 6, "s150-sm-allprograms", 34, false)] {
        let dpi = Dpi::from_quarters(q).unwrap();
        let shot = capture(name);
        let now = bevel_menu(dpi, |m| {
            m.programs.clear();
            m.list = Some(owners_list(accessories));
        });
        let g = sm::Geo::of(dpi);
        let r = Rect::new(0, 0, g.left_w, now.height);
        let mut shot_menu = Framebuffer::new(now.width, now.height, 0);
        for y in 0..now.height {
            for x in 0..now.width {
                shot_menu.set(x, y, shot.get(x, top + y));
            }
        }
        let zoom = if q == 4 { 2 } else { 1 };
        let mut s = Sheet::new(2 * (g.left_w * zoom + 20) + 20, 46 + now.height * zoom + 10, &format!("{n}. All Programs opened in place at size {}, enlarged {zoom} times (pictures of programs are your PC's own)", q as f32 / 4.0));
        s.add(&now, r, zoom, "Bevel95 (pictures left out)");
        s.add(&shot_menu, r, zoom, "Your Windows 7 (capture)");
        s.save(&format!("0{n}-all-programs-{}.png", q * 25));
    }
    // 04: the bar's menu at 1.5.
    {
        let dpi = Dpi::P150;
        let menu = owners_bar_menu(&[2, 3, 4]);
        let l = popup::layout(&menu, dpi);
        let mut fb = Framebuffer::new(l.width, l.height, 0);
        popup::paint(&mut fb, &menu, &l, dpi);
        let shot = capture("s150-taskbar-menu");
        let mut s = Sheet::new(2 * (3 * l.width + 20) + 20, 46 + 3 * l.height + 10, "4. The bar's menu in Windows 7's look at size 1.5, enlarged 3 times");
        s.add(&fb, Rect::new(0, 0, l.width, l.height), 3, "Bevel95");
        s.add(&shot, Rect::new(600, 494, l.width, l.height), 3, "Your Windows 7 (capture)");
        s.save("04-bar-menu-150.png");
    }
    // 05: a stack's list and the clock's tooltip at 100%.
    {
        let dpi = Dpi::P100;
        let mut menu = bevel_core::paint::Menu::new(["Libraries", "Computer", "Computer"].iter().map(|n| bevel_core::paint::MenuEntry::item(n, None)).collect());
        menu.hover = Some(2);
        let l = popup::list_layout(&menu, dpi);
        let mut list = Framebuffer::new(l.width, l.height, 0);
        popup::list_paint(&mut list, &menu, &l, dpi);
        let text = "Wednesday, November 25, 2026";
        let (w, h) = popup::tooltip_size(dpi, text);
        let mut tip = Framebuffer::new(w, h, 0);
        popup::tooltip_paint(&mut tip, dpi, text, 0xFFFF_FFFF);
        let mut s = Sheet::new(2 * (4 * l.width + 20) + 20, 46 + 4 * l.height + 30 + 4 * h + 10, "5. A stack's list (its last window under the pointer) and the clock's tooltip at size 1, enlarged 4 times");
        s.add(&list, Rect::new(0, 0, l.width, l.height), 4, "Bevel95 (pictures left out)");
        s.add(&capture("task-three-list-hot-raw"), Rect::new(79, 728 - l.height, l.width, l.height), 4, "Your Windows 7 (with the pointer)");
        let y0 = 46 + 4 * l.height + 20;
        for (k, src, at) in [(0, &tip, (0, 0)), (1, &capture("tray-clock-tooltip"), (1024 - w, 728 - h))] {
            for y in 0..h * 2 {
                for x in 0..w * 2 {
                    s.fb.set(10 + k * (2 * w + 20) + x, y0 + y, 0xFF00_0000 | src.get(at.0 + x / 2, at.1 + y / 2));
                }
            }
        }
        s.save("05-list-and-tooltip-100.png");
    }
    // 06, 07: thicker lines off and on, at 1.5 and at 2: the bar's left part and the menu's foot.
    for (n, dpi) in [(6, Dpi::P150), (7, Dpi::P200)] {
        let mut bar = bar_scene(explorer_states(), Orb::Normal, Press::Normal, Press::Normal);
        bar.time = "3:20 PM".into();
        bar.date = "11/25/2026".into();
        bar.clock_space = seven::clock_space_for(dpi.letters(false), &bar.time, &bar.date);
        let draw_bar = |thick: bool| {
            let mut l = seven::layout_at(dpi, 1024, bar.slots.len(), 2, bar.clock_space);
            l.thick = seven::thick_lines(dpi, thick);
            let mut fb = Framebuffer::new(1024, l.height, 0);
            seven::paint(&mut fb, &bar, &l, dpi.letters(false));
            fb
        };
        let (off, on) = (draw_bar(false), draw_bar(true));
        let bw = 360.min(off.width);
        let (moff, mon) = (bevel_menu(dpi, |_| {}), bevel_menu(dpi, |m| m.thick = true));
        let foot = Rect::new(0, moff.height - 160 * dpi.quarters() / 4, moff.width, 160 * dpi.quarters() / 4);
        let mut s = Sheet::new(2 * (3 * bw + 20) + 20, 46 + 3 * off.height + 40 + 2 * foot.h + 10, &format!("{n}. Thicker lines at size {}: off (as Windows 7) and on (Bevel95's own), enlarged 3 times (the menu's foot 2 times)", dpi.quarters() as f32 / 4.0));
        s.add(&off, Rect::new(0, 0, bw, off.height), 3, "Off: one-pixel lines, as Windows 7");
        s.add(&on, Rect::new(0, 0, bw, on.height), 3, "On: two-pixel lines");
        let y0 = 46 + 3 * off.height + 30;
        for (k, src) in [(0, &moff), (1, &mon)] {
            for y in 0..foot.h * 2 {
                for x in 0..(foot.w * 2).min(3 * bw + 10) {
                    s.fb.set(10 + k * (3 * bw + 20) + x, y0 + y, 0xFF00_0000 | src.get(foot.x + x / 2, foot.y + y / 2));
                }
            }
        }
        s.save(&format!("0{n}-thicker-lines-{}.png", dpi.quarters() * 25));
    }
}

/// Where Windows 7 puts All Programs' row names: the shift (from where the core draws them) that
/// leaves the fewest differing pixels in the rows' letters, per scale.
#[test]
#[ignore = "a probe: the list's letters"]
fn probe_list_letters() {
    for (q, name, top) in [(4, "sm-allprograms", 252), (5, "s125-sm-allprograms", 144), (6, "s150-sm-allprograms", 34), (7, "s175-sm-allprograms", 0), (8, "s200-sm-allprograms", 0)] {
        let dpi = Dpi::from_quarters(q).unwrap();
        let shot = capture(name);
        let mut menu = owners_menu_at(dpi, None, false);
        menu.programs.clear();
        menu.list = Some(owners_list(false));
        let h = menu.height;
        let l = sm::layout(&menu, top + h);
        let mut blank = menu.clone();
        for r in &mut blank.list.as_mut().unwrap().rows {
            r.name.clear();
        }
        let mut base = Framebuffer::new(l.geo.width, h, 0);
        sm::paint(&mut base, &blank, &l);
        let mut full = Framebuffer::new(l.geo.width, h, 0);
        sm::paint(&mut full, &menu, &l);
        let a = l.list_area;
        let icons = |x: i32, y: i32| l.list_icons.iter().any(|r| r.inset(-1, -1, -1, -1).contains(x, y));
        let mut best = (usize::MAX, 0, 0);
        for dy in -4..=4 {
            for dx in -4..=4 {
                let mut ne = 0;
                for y in a.y..a.bottom() {
                    for x in a.x..a.right() {
                        if icons(x, y) {
                            continue;
                        }
                        let (sx, sy) = (x - dx, y - dy);
                        let moved = a.contains(sx, sy) && full.get(sx, sy) != base.get(sx, sy);
                        let mine = if moved { full.get(sx, sy) } else { base.get(x, y) };
                        if rgb(mine) != rgb(shot.get(x, top + y)) {
                            ne += 1;
                        }
                    }
                }
                best = best.min((ne, dx, dy));
            }
        }
        println!("{} list names: shift {},{} leaves {} differing", q * 25, best.1, best.2, best.0);
    }
}

#[test]
#[ignore = "a probe: where the full bar's buttons stand"]
fn probe_full_bar() {
    let desk = capture("desktop");
    for name in ["task-bar-filling-15", "task-bar-filling-16", "task-bar-filling-17", "task-bar-filling-18", "task-bar-filling-19", "task-bar-filling-20", "task-bar-filling-21", "task-bar-full"] {
        let shot = capture(name);
        // A button's outline: row 20, a pixel much darker than the bar behind it.
        let lum = |p: u32| ((p >> 16) & 0xFF) + ((p >> 8) & 0xFF) + (p & 0xFF);
        // The frames' bottom row (bar row 38) under no icon: a frame's outline begins where the
        // row turns dark after the bar.
        let row = 728 + 38;
        let dark: Vec<bool> = (0..1024).map(|x| lum(shot.get(x, row)) + 60 < lum(desk.get(x, row))).collect();
        let starts: Vec<usize> = (57..870).filter(|&x| dark[x] && !dark[x - 1]).collect();
        let steps: Vec<usize> = starts.windows(2).map(|w| w[1] - w[0]).collect();
        println!("{name}: starts {starts:?}\n   steps {steps:?}");
    }
}

/// PICK="capture,x0,width": which theme picture state (ids 1014..1017, 1022, 1023) laid over the
/// bar of `desktop` matches the capture's slot best (outside the icon box).
/// Prints what the 125% and 150% captures show: the pictures' sizes, the body column, the runs of
/// one colour along the bar's middle row and its third row (where the parts begin and end).
#[test]
#[ignore = "a probe: the bar at 125% and 150%"]
fn probe_dpi() {
    for id in [6805u32, 6806, 6807, 6808] {
        let p = explorer_png(id);
        println!("explorer {id}: {}x{}", p.width, p.height);
    }
    for id in [1062u32, 1063, 1064, 841, 1010, 1014, 1022, 1107] {
        let p = theme_image(id);
        println!("theme {id}: {}x{}", p.width, p.height);
    }
    let d100 = capture("desktop");
    println!("100% body column x500: {:?}", (0..40).map(|y| format!("{:06X}", rgb(d100.get(500, 728 + y)))).collect::<Vec<_>>());
    for (name, top, h) in [("dpi125-desktop", 720, 48), ("dpi150-desktop", 712, 56), ("dpi125-task-running", 720, 48), ("dpi150-task-running", 712, 56)] {
        let s = capture(name);
        println!("{name}: body column x500: {:?}", (0..h).map(|y| format!("{:06X}", rgb(s.get(500, top + y)))).collect::<Vec<_>>());
        for row in [2, h / 2, h - 2] {
            let mut runs = Vec::new();
            let mut start = 0;
            for x in 1..=1024 {
                if x == 1024 || s.get(x, top + row) != s.get(start, top + row) {
                    if x - start >= 1 {
                        runs.push(format!("{start}+{}:{:06X}", x - start, rgb(s.get(start, top + row))));
                    }
                    start = x;
                }
            }
            let long: Vec<&String> = runs.iter().filter(|r| r.split('+').nth(1).unwrap().split(':').next().unwrap().parse::<i32>().unwrap() >= 3).collect();
            println!("  row {row}: {} runs; 3 or longer: {long:?}", runs.len());
        }
        // above the bar: where the orb overhangs
        let over: Vec<i32> = (0..100).filter(|&x| s.get(x, top - 1) != s.get(200, top - 1)).collect();
        println!("  row above the bar differs from x200 at {:?}", over.first().zip(over.last()));
    }
}

/// The bounding box of the pixels with any alpha in rows `y0..y0+h` of `img`.
fn alpha_box(img: &Framebuffer, y0: i32, h: i32) -> (i32, i32, i32, i32) {
    let (mut l, mut t, mut r, mut b) = (i32::MAX, i32::MAX, -1, -1);
    for y in 0..h {
        for x in 0..img.width {
            if img.get(x, y0 + y) >> 24 != 0 {
                (l, t, r, b) = (l.min(x), t.min(y), r.max(x), b.max(y));
            }
        }
    }
    (l, t, r - l + 1, b - t + 1)
}

/// Where the orb, the arrow button and Show desktop stand at 125% and 150%, and how the task
/// button's frame is stretched.
#[test]
#[ignore = "a probe: the parts' places at 125% and 150%"]
fn probe_dpi_parts() {
    for (id, states) in [(1062u32, 3), (1063, 3), (1064, 3)] {
        let img = theme_image(id);
        let h = img.height / states;
        println!("theme {id} state 1 box {:?} (state height {h})", alpha_box(&img, 0, h));
    }
    for id in [6805u32, 6806, 6807] {
        let img = explorer_png(id);
        println!("explorer {id} state 1 box {:?}", alpha_box(&img, 0, img.width));
    }
    // The orb: explorer picture state 1 (straight alpha) over the zone column, at offsets.
    for (name, top, h, id) in [("desktop", 728, 40, 6805u32), ("dpi125-desktop", 720, 48, 6806), ("dpi150-desktop", 712, 56, 6807)] {
        let s = capture(name);
        let img = explorer_png(id);
        let side = img.width;
        let zone = s.get(2, top + 2); // a zone pixel (row 2: the body row)
        let mut best = (usize::MAX, 0, 0);
        for dx in -3..=3 {
            for dy in -16..=0 {
                let mut differ = 0;
                for y in 2..h {
                    for x in 0..side + 2 {
                        let (sx, sy) = (x - dx, y - dy);
                        let under = if y >= 2 { s.get(1, top + y) } else { zone };
                        let mine = if (0..side).contains(&sx) && (0..side).contains(&sy) { over_straight(under, img.get(sx, sy)) } else { under };
                        if rgb(mine) != rgb(s.get(x, top + y)) {
                            differ += 1;
                        }
                    }
                }
                if differ < best.0 {
                    best = (differ, dx, dy);
                }
            }
        }
        println!("{name}: orb {id} best at dx {} dy {}: {} differ", best.1, best.2, best.0);
        // The blend's rounding: premultiplied first (several roundings), then laid.
        let (dx, dy) = (best.1, best.2);
        type Blend = fn(u32, u32) -> u32;
        let blends: [(&str, Blend); 4] = [
            ("straight", over_straight),
            ("pm round", |d, s| over_premultiplied(d, { let a = s >> 24; let f = |c: u32| (c * a + 127) / 255; (a << 24) | (f((s >> 16) & 0xFF) << 16) | (f((s >> 8) & 0xFF) << 8) | f(s & 0xFF) })),
            ("pm floor", |d, s| over_premultiplied(d, { let a = s >> 24; let f = |c: u32| c * a / 255; (a << 24) | (f((s >> 16) & 0xFF) << 16) | (f((s >> 8) & 0xFF) << 8) | f(s & 0xFF) })),
            ("pm >>8", |d, s| { let a = s >> 24; let f = |sh: u32| { let (c, dv) = ((s >> sh) & 0xFF, (d >> sh) & 0xFF); ((c * a + dv * (255 - a)) >> 8).min(255) }; 0xFF00_0000 | (f(16) << 16) | (f(8) << 8) | f(0) }),
        ];
        for (what, blend) in blends {
            let mut differ = 0;
            for y in 2..h {
                for x in 0..side + 2 {
                    let (sx, sy) = (x - dx, y - dy);
                    let under = s.get(1, top + y);
                    let mine = if (0..side).contains(&sx) && (0..side).contains(&sy) { blend(under, img.get(sx, sy)) } else { under };
                    if rgb(mine) != rgb(s.get(x, top + y)) {
                        differ += 1;
                    }
                }
            }
            println!("   blend {what}: {differ} differ");
        }
    }
    // The running button's frame (theme 1014 state 1, 60x40) at 125% (68x48 at 141) and 150%
    // (76x56 at 164), over the desktop capture's bar, outside the icon box: stretched how?
    let b = theme_image(1014);
    let bilinear = |fx: f64, fy: f64, state: i32| -> u32 {
        let (x0, y0) = (fx.floor().clamp(0.0, 59.0) as i32, fy.floor().clamp(0.0, 39.0) as i32);
        let (x1, y1) = ((x0 + 1).min(59), (y0 + 1).min(39));
        let (tx, ty) = ((fx - f64::from(x0)).clamp(0.0, 1.0), (fy - f64::from(y0)).clamp(0.0, 1.0));
        let p = |x: i32, y: i32| b.get(x, state * 40 + y);
        let mut out = 0u32;
        for sh in [24, 16, 8, 0] {
            let c = |q: u32| f64::from((q >> sh) & 0xFF);
            let v = c(p(x0, y0)) * (1.0 - tx) * (1.0 - ty) + c(p(x1, y0)) * tx * (1.0 - ty) + c(p(x0, y1)) * (1.0 - tx) * ty + c(p(x1, y1)) * tx * ty;
            out |= (v.round() as u32).min(255) << sh;
        }
        out
    };
    for (name, desk, top, x0, w, h, state) in [
        ("dpi125-task-running", "dpi125-desktop", 720, 141, 68, 48, 0),
        ("dpi125-task-running-front", "dpi125-desktop", 720, 141, 68, 48, 3),
        ("dpi150-task-running", "dpi150-desktop", 712, 164, 76, 56, 0),
        ("dpi150-task-running-front", "dpi150-desktop", 712, 164, 76, 56, 3),
    ] {
        let s = capture(name);
        let d = capture(desk);
        let icon = w - 28;
        type Variant<'a> = (&'a str, Box<dyn Fn(i32, i32) -> u32 + 'a>);
        let variants: Vec<Variant> = vec![
            ("nearest, margins 3", Box::new(|x, y| b.get(seven::stretch_index(x, w, 60, 3, 3), state * 40 + seven::stretch_index(y, h, 40, 3, 3)))),
            ("bilinear, whole", Box::new(|x, y| bilinear((f64::from(x) + 0.5) * 60.0 / f64::from(w) - 0.5, (f64::from(y) + 0.5) * 40.0 / f64::from(h) - 0.5, state))),
            ("bilinear, margins 3 kept", Box::new(|x, y| {
                let m = |d: i32, dn: i32, sn: i32| -> f64 {
                    if d < 3 {
                        f64::from(d)
                    } else if d >= dn - 3 {
                        f64::from(sn - (dn - d))
                    } else {
                        3.0 + (f64::from(d - 3) + 0.5) * f64::from(sn - 6) / f64::from(dn - 6) - 0.5
                    }
                };
                bilinear(m(x, w, 60), m(y, h, 40), state)
            })),
        ];
        for (what, f) in &variants {
            let mut differ = 0;
            let mut total = 0;
            for y in 0..h {
                for x in 0..w {
                    if (14..14 + icon).contains(&x) && (4..4 + icon).contains(&y) {
                        continue;
                    }
                    total += 1;
                    let mine = over_premultiplied(d.get(x0 + x, top + y), f(x, y));
                    if rgb(mine) != rgb(s.get(x0 + x, top + y)) {
                        differ += 1;
                    }
                }
            }
            println!("{name}: {what}: {differ} of {total} differ");
        }
    }
    // Show desktop: a column at 125% and 150% against the 100% one.
    for (name, top, h) in [("desktop", 728, 40), ("dpi125-desktop", 720, 48), ("dpi150-desktop", 712, 56)] {
        let s = capture(name);
        println!("{name}: show desktop column 1015: {:?}", (0..h).map(|y| format!("{:06X}", rgb(s.get(1015, top + y)))).collect::<Vec<_>>());
        println!("{name}: show desktop row 20: {:?}", (1005..1024).map(|x| format!("{:06X}", rgb(s.get(x, top + 20)))).collect::<Vec<_>>());
    }
}

#[test]
#[ignore = "a probe: which theme picture a slot shows (PICK=capture,x0,width)"]
fn pick() {
    let spec = std::env::var("PICK").unwrap();
    let p: Vec<&str> = spec.split(',').collect();
    let shot = capture(p[0]);
    let (x0, w): (i32, i32) = (p[1].parse().unwrap(), p[2].parse().unwrap());
    let desk = capture("desktop");
    let mut results = Vec::new();
    for id in [1014u32, 1015, 1016, 1017, 1022, 1023] {
        let img = theme_image(id);
        for state in 0..img.height / 40 {
            let mut m = 0;
            let mut total = 0;
            for y in 0..40 {
                for x in 0..w {
                    if (x0 + 14..x0 + 46).contains(&(x0 + x)) && (4..36).contains(&y) {
                        continue;
                    }
                    total += 1;
                    let sx = bevel_core::seven::stretch_index(x, w, img.width, 3, 3);
                    let mine = over_premultiplied(desk.get(x0 + x, 728 + y), img.get(sx.min(img.width - 1), state * 40 + y));
                    if rgb(mine) == rgb(shot.get(x0 + x, 728 + y)) {
                        m += 1;
                    }
                }
            }
            results.push((m, id, state + 1, total));
        }
    }
    results.sort_by(|a, b| b.cmp(a));
    for r in results.iter().take(6) {
        println!("{} of {}: picture {} state {}", r.0, r.3, r.1, r.2);
    }
}

#[test]
#[ignore = "a probe: prints how Windows' own pictures meet the captures"]
fn probe() {
    let desk = capture("desktop");
    let top = 728;
    // The running button: theme 1014 state 1 over the bar.
    let running = capture("task-running");
    let b = theme_image(1014);
    for (state, shot, x0) in [(0, &running, 121), (3, &capture("task-running-front"), 121)] {
        let mut differ = 0;
        let mut total = 0;
        for y in 0..40 {
            for x in 0..60 {
                let icon = (14..46).contains(&x) && (4..36).contains(&y);
                if icon {
                    continue;
                }
                total += 1;
                let bg = desk.get(x0 + x, top + y);
                let mine = over_premultiplied(bg, b.get(x, state * 40 + y));
                if rgb(mine) != rgb(shot.get(x0 + x, top + y)) {
                    differ += 1;
                }
            }
        }
        println!("button state {}: {differ} of {total} differ", state + 1);
    }
    // The orb: 6805 (straight) at x 0, y top-7.
    let orb = explorer_png(6805);
    for (state, name) in [(0, "desktop"), (1, "orb-hot"), (2, "orb-pressed")] {
        let shot = capture(name);
        let mut differ = 0;
        let mut most = 0;
        for y in 7..47 {
            for x in 0..54 {
                let sy = top - 7 + y;
                let bg = desk.get(880, sy);
                let mine = over_straight(bg, orb.get(x, state * 54 + y));
                let d = rgb(mine) ^ rgb(shot.get(x, sy));
                if d != 0 {
                    differ += 1;
                    let diff = [16, 8, 0].iter().map(|&s| (((mine >> s) & 0xFF) as i32 - ((shot.get(x, sy) >> s) & 0xFF) as i32).abs()).max().unwrap();
                    most = most.max(diff);
                }
            }
        }
        println!("orb state {state} ({name}): {differ} differ, most {most}");
    }
    println!("sizes: desktop {}x{}", desk.width, desk.height);
}

#[test]
#[ignore = "a probe: the Start menu's right column against theme 782 and the frame 783"]
fn probe_menu() {
    let sm = capture("startmenu");
    let (mt, h) = (252, 476);
    let col = theme_image(782);
    let frame = theme_image(783);
    let frame2 = theme_image(784);
    println!("782 {}x{}, 783 {}x{}, 784 {}x{}", col.width, col.height, frame.width, frame.height, frame2.width, frame2.height);
    for y in [0, 5, 10, 11, 12, 13, 20, 50, 100, 200, 300, 400, 440, 460, 470, 474, 475] {
        let c = sm.get(330, mt + y);
        let e = sm.get(409, mt + y);
        let l = sm.get(4, mt + y);
        println!("row {y:3}: right col {:06X}  right edge {:06X}  left frame x4 {:06X}", rgb(c), rgb(e), rgb(l));
    }
    for y in [0, 5, 10, 11, 12, 20, 100, 200, 300, 341] {
        println!("782 row {y:3}: x13 {:08X} x0 {:08X} x26 {:08X}", col.get(13, y), col.get(0, y), col.get(26, y));
    }
    for y in [0, 10, 20, 25, 30, 40, 53] {
        println!("783 row {y:2}: x0 {:08X} x5 {:08X} x22 {:08X} x30 {:08X} x43 {:08X}", frame.get(0, y), frame.get(5, y), frame.get(22, y), frame.get(30, y), frame.get(43, y));
    }
    let _ = h;
}

#[test]
#[ignore = "a probe: the right column's gradient against 777/778 stretched"]
fn probe_stretch() {
    let sm = capture("startmenu");
    let mt = 252;
    let shot: Vec<u32> = (0..476).map(|y| rgb(sm.get(406, mt + y))).collect();
    let shot2: Vec<u32> = (0..476).map(|y| rgb(sm.get(263, mt + y))).collect();
    for (id, x) in [(777u32, 0), (777, 4), (778, 7), (778, 1)] {
        let img = theme_image(id);
        let src: Vec<u32> = (0..img.height).map(|y| rgb(img.get(x, y))).collect();
        // Every placement: destination rows y0..y0+hd, the top `t` rows kept, the rest stretched
        // nearest (several roundings); count matches against the capture's column.
        let mut best = (0usize, 0, 0, 0, 0);
        for t in [0, 8, 11, 12] {
            for y0 in 0..40 {
                for hd in 380..=476 - y0 {
                    for mode in 0..3 {
                        let mut m = 0;
                        for dy in 0..hd {
                            let sy = if dy < t {
                                i64::from(dy)
                            } else {
                                let (sn, dn) = ((src.len() as i32 - t) as i64, (hd - t) as i64);
                                let k = (dy - t) as i64;
                                t as i64 + match mode {
                                    0 => k * sn / dn,
                                    1 => (2 * k * sn + sn) / (2 * dn),
                                    _ => ((k * sn) + dn / 2) / dn,
                                }
                                .min(sn - 1)
                            } as usize;
                            let c: &Vec<u32> = if x == 0 || x == 7 { &shot } else { &shot2 };
                            if src[sy] == c[(y0 + dy) as usize] {
                                m += 1;
                            }
                        }
                        if m > best.0 {
                            best = (m, t, y0, hd, mode);
                        }
                    }
                }
            }
        }
        println!("{id} col {x} ({} rows): best {} matches, top kept {}, from row {}, {} rows, rounding {}", src.len(), best.0, best.1, best.2, best.3, best.4);
    }
}

/// The source row (of `src` rows, the first `top` kept) that destination row `dy` of `dst` rows
/// is drawn from: a nearest stretch, each row from the source row under its centre.
fn stretch_row(dy: i32, dst: i32, src: i32, top: i32) -> i32 {
    if dy < top {
        return dy;
    }
    let (sn, dn, k) = ((src - top) as i64, (dst - top) as i64, (dy - top) as i64);
    top + ((2 * k * sn + sn) / (2 * dn)).min(sn - 1) as i32
}

#[test]
#[ignore = "a probe: one rule for both heights (the owner's 476 and the screenshot's 485)"]
fn probe_two_heights() {
    let sm = capture("startmenu");
    let mt = 252;
    let shot_path = private().join("probes").join("win7").join("shots").join("betawiki").join("7601-ThemeBasic.png");
    let shot = read_png(&shot_path);
    let st = 860 - 485;
    for src_rows in [373] {
        // The capture's row for each source row (476: rows 8..422 stretched from `src_rows`).
        let mut from_src = vec![None; src_rows as usize];
        for dy in 0..422 {
            let s = stretch_row(dy, 422, src_rows, 8);
            from_src[s as usize].get_or_insert(dy);
        }
        let missing = from_src.iter().filter(|r| r.is_none()).count();
        for (name, xs) in [("frame", 0..9), ("pane edge", 259..261), ("right col left", 261..275), ("right col right", 396..409), ("right edge", 409..411)] {
            let (mut eq, mut ne) = (0, 0);
            for x in xs {
                for dy in 0..431 {
                    let s = stretch_row(dy, 431, src_rows, 8);
                    let Some(c) = from_src[s as usize] else { continue };
                    if rgb(sm.get(x, mt + c)) == rgb(shot.get(x, st + dy)) {
                        eq += 1;
                    } else {
                        ne += 1;
                    }
                }
            }
            println!("{src_rows} source rows ({missing} not seen): {name}: {eq} equal, {ne} differ");
        }
        // The bottom 54 rows: the same at both heights?
        let (mut eq, mut ne) = (0, 0);
        for x in (0..9).chain(259..275).chain(396..411) {
            for up in 1..=54 {
                if rgb(sm.get(x, mt + 476 - up)) == rgb(shot.get(x, st + 485 - up)) { eq += 1 } else { ne += 1 }
            }
        }
        println!("bottom 54 rows: {eq} equal, {ne} differ");
    }
}

#[test]
#[ignore = "a probe: the frame's and the edges' columns against every tall theme picture"]
fn probe_columns() {
    let sm = capture("startmenu");
    let mt = 252;
    for cx in [1, 2, 4, 6, 7, 8, 259, 260, 409] {
        let shot: Vec<u32> = (0..476).map(|y| rgb(sm.get(cx, mt + y))).collect();
        let mut best = (0usize, 0u32, 0, 0, 0, 0);
        for id in [777u32, 778, 781, 782, 785] {
            let img = theme_image(id);
            for x in 0..img.width {
                let src: Vec<u32> = (0..img.height).map(|y| img.get(x, y)).collect();
                if src.iter().all(|p| p >> 24 == 0) {
                    continue;
                }
                for top in [0, 6, 8, 11, 12, 13] {
                    for y0 in 0..14 {
                        for hd in 300..=476 - y0 {
                            let mut m = 0;
                            for dy in 0..hd {
                                let s = stretch_row(dy, hd, img.height, top) as usize;
                                // opaque only: a see-through pixel is laid over something else
                                if src[s] >> 24 == 255 && rgb(src[s]) == shot[(y0 + dy) as usize] {
                                    m += 1;
                                }
                            }
                            if m > best.0 {
                                best = (m, id, x, top, y0, hd);
                            }
                        }
                    }
                }
            }
        }
        println!("menu column {cx}: best {} rows from {} col {} (top kept {}), rows {}..{}", best.0, best.1, best.2, best.3, best.4, best.4 + best.5);
    }
}

/// The column of a picture `w` wide (margins `left`, `right` kept, the middle stretched nearest)
/// that destination column `dx` of `dw` columns is drawn from.
fn stretch_col(dx: i32, dw: i32, w: i32, left: i32, right: i32) -> i32 {
    if dx < left {
        dx
    } else if dx >= dw - right {
        w - (dw - dx)
    } else {
        let (sn, dn, k) = ((w - left - right) as i64, (dw - left - right) as i64, (dx - left) as i64);
        left + ((2 * k * sn + sn) / (2 * dn)).min(sn - 1) as i32
    }
}

/// The menu's background at height `h` from 781 (left, rows 0..h-84) and 777 (right, rows
/// 0..h-54), `bottom` giving the fixed bottom rows (x, rows up from the bottom).
fn menu_model(h: i32, left: &Framebuffer, right: &Framebuffer, bottom: &dyn Fn(i32, i32) -> u32, x: i32, y: i32) -> Option<u32> {
    if x < 261 {
        if y >= h - 84 {
            return Some(bottom(x, h - y));
        }
        let sx = stretch_col(x, 261, left.width, 12, 6);
        let sy = stretch_row(y, h - 84, left.height, 11);
        let p = left.get(sx, sy);
        (p >> 24 == 255).then_some(p)
    } else {
        if y >= h - 54 {
            return Some(bottom(x, h - y));
        }
        let sx = stretch_col(x - 261, 150, right.width, 0, 8);
        let sy = stretch_row(y, h - 54, right.height, 8);
        let p = right.get(sx, sy);
        (p >> 24 == 255).then_some(p)
    }
}

#[test]
#[ignore = "a probe: the menu's background model against both heights"]
fn probe_menu_model() {
    let sm = capture("startmenu");
    let mt = 252;
    let shot = read_png(&private().join("probes").join("win7").join("shots").join("betawiki").join("7601-ThemeBasic.png"));
    let st = 860 - 485;
    let left = theme_image(781);
    for rid in [777u32, 778] {
        let right = theme_image(rid);
        let bottom = |x: i32, up: i32| sm.get(x, mt + 476 - up);
        for (name, img, top, h) in [("476 (owner)", &sm, mt, 476), ("485 (screenshot)", &shot, st, 485)] {
            let mut by_region: std::collections::BTreeMap<&str, (usize, usize, usize)> = Default::default();
            for y in 0..h {
                for x in 0..411 {
                    let region = if x < 9 { "frame" } else if x < 259 { "left pane" } else if x < 261 { "pane edge" } else if x < 409 { "right column" } else { "right edge" };
                    let e = by_region.entry(region).or_default();
                    match menu_model(h, &left, &right, &bottom, x, y) {
                        None => e.2 += 1,
                        Some(p) if rgb(p) == rgb(img.get(x, top + y)) => e.0 += 1,
                        Some(_) => e.1 += 1,
                    }
                }
            }
            println!("right {rid}, {name}: {by_region:?}");
        }
    }
}

/// Premultiplied `pic` (state `state` of `states` stacked) stretched to `w`x`h` (margins left,
/// right, top, bottom kept) over `dst` at (x0, y0).
#[allow(clippy::too_many_arguments)]
fn draw_stretched(dst: &mut Framebuffer, pic: &Framebuffer, states: i32, state: i32, x0: i32, y0: i32, w: i32, h: i32, m: (i32, i32, i32, i32)) {
    let sh = pic.height / states;
    for y in 0..h {
        for x in 0..w {
            let sx = stretch_col(x, w, pic.width, m.0, m.1);
            let sy = stretch_col(y, h, sh, m.2, m.3);
            let p = pic.get(sx, state * sh + sy);
            let d = dst.get(x0 + x, y0 + y);
            dst.set(x0 + x, y0 + y, over_premultiplied(d, p));
        }
    }
}

#[test]
#[ignore = "a probe: the Shut down button from 787/788 and its arrow glyph"]
fn probe_shutdown() {
    for (name, state) in [("startmenu", 0), ("sm-shutdown-hot", 1), ("sm-shutdown-pressed", 2)] {
        let sm = capture(name);
        let (mt, h) = (252, 476);
        let y0 = mt + h - 43;
        for (bw, aw, bx_shift) in [(72, 24, -1), (73, 23, -1), (71, 24, -1), (72, 25, -1), (74, 23, -1)] {
            let mut fb = Framebuffer::new(1024, 768, 0);
            for y in 0..768 {
                for x in 0..1024 {
                    fb.set(x, y, sm.get(x, y));
                }
            }
            // the background: the right column's colour under the button, from a column beside it
            for y in y0..y0 + 24 {
                for x in 265..366 {
                    fb.set(x, y, sm.get(264, y));
                }
            }
            let bx = 267 + bx_shift;
            draw_stretched(&mut fb, &theme_image(787), 3, state, bx, y0, bw, 24, (4, 3, 4, 4));
            draw_stretched(&mut fb, &theme_image(788), 3, 0, bx + bw - 1, y0, aw, 24, (4, 3, 4, 4));
            let glyph = theme_image(791);
            let gh = glyph.height / 3;
            let (gx, gy) = (bx + bw - 1 + (aw - glyph.width) / 2, y0 + (24 - gh) / 2);
            for y in 0..gh {
                for x in 0..glyph.width {
                    let d = fb.get(gx + x, gy + y);
                    fb.set(gx + x, gy + y, over_premultiplied(d, glyph.get(x, y)));
                }
            }
            let (mut eq, mut ne) = (0, 0);
            for y in y0..y0 + 24 {
                for x in 265..366 {
                    let letters = (271..335).contains(&x) && (y0 + 5..y0 + 19).contains(&y);
                    if letters {
                        continue;
                    }
                    if rgb(fb.get(x, y)) == rgb(sm.get(x, y)) { eq += 1 } else { ne += 1 }
                }
            }
            println!("{name}: button {bw} + arrow {aw}: {eq} equal, {ne} differ");
        }
    }
    let g = theme_image(791);
    println!("791 {}x{}; 757 18x18", g.width, g.height);
}

fn art_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("art").join("assets").join("seven")
}

fn read_rgba(name: &str, w: i32) -> Option<Framebuffer> {
    let bytes = std::fs::read(art_dir().join(format!("{name}.rgba"))).ok()?;
    let pixels: Vec<u32> = bytes.chunks(4).map(|c| u32::from_be_bytes([c[3], c[0], c[1], c[2]])).collect();
    let h = pixels.len() as i32 / w;
    Some(Framebuffer { width: w, height: h, pixels })
}

fn write_rgba(name: &str, fb: &Framebuffer) {
    let bytes: Vec<u8> = fb.pixels.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]).collect();
    std::fs::write(art_dir().join(format!("{name}.rgba")), bytes).unwrap();
    println!("wrote {name}.rgba ({}x{})", fb.width, fb.height);
}

fn cut(img: &Framebuffer, x0: i32, y0: i32, w: i32, h: i32) -> Framebuffer {
    let pixels = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| img.get(x0 + x, y0 + y)).collect();
    Framebuffer { width: w, height: h, pixels }
}

/// Where `small` stands in `big` (searched in rows y0.., any column), opaque pixels compared.
fn find(big: &Framebuffer, small: &Framebuffer, y0: i32) -> Option<(i32, i32)> {
    for y in y0..=big.height - small.height {
        for x in 0..=big.width - small.width {
            let same = (0..small.height).all(|sy| (0..small.width).all(|sx| rgb(big.get(x + sx, y + sy)) == rgb(small.get(sx, sy))));
            if same {
                return Some((x, y));
            }
        }
    }
    None
}

#[test]
#[ignore = "a probe: where the first-pass bar pictures stand in the owner's capture"]
fn probe_first_pass() {
    let desk = capture("desktop");
    for (name, w) in [("bar-fade", 40), ("bar-zone", 1), ("orb", 56), ("tray-arrow", 9), ("show-desktop", 15)] {
        let pic = read_rgba(name, w).unwrap();
        let first = cut(&pic, 0, 0, w, pic.height.min(40));
        println!("{name}: {:?}", find(&desk, &first, 700));
    }
    let sm = capture("startmenu");
    let open = read_rgba("orb", 56).map(|p| cut(&p, 0, 40, 56, 40)).unwrap();
    println!("orb menu-open: {:?}", find(&sm, &open, 700));
}

/// Stacks pictures of one width top to bottom.
fn stack(parts: &[Framebuffer]) -> Framebuffer {
    let w = parts[0].width;
    assert!(parts.iter().all(|p| p.width == w));
    Framebuffer { width: w, height: parts.iter().map(|p| p.height).sum(), pixels: parts.iter().flat_map(|p| p.pixels.clone()).collect() }
}

/// Writes Windows 7's pictures into art/assets/seven from the owner's own Windows (brief 116):
/// the theme's pictures as stored (premultiplied: `-pm`), cuts from the Reference PC's captures
/// where Explorer draws in code or the theme's picture is laid over something only the capture
/// shows. Run on request: `cargo test -p bevel-core --test seven_pc -- --ignored cut_seven_art`.
#[test]
#[ignore = "writes art/assets/seven from the owner's Windows 7; run on request"]
fn cut_seven_art() {
    let desk = capture("desktop");
    let top = 728;
    // The bar: the first-pass pictures stand in the owner's capture pixel for pixel (probe_first_pass);
    // cut again from it.
    write_rgba("bar-fade", &cut(&desk, 824, top, 40, 40));
    write_rgba("bar-zone", &cut(&desk, 880, top, 1, 40));
    write_rgba("tray-arrow", &cut(&desk, 870, 746, 9, 7));
    // Show desktop: normal, under the pointer, pressed.
    let show: Vec<Framebuffer> = ["desktop", "showdesktop-hot", "showdesktop-pressed"].iter().map(|n| cut(&capture(n), 1009, top, 15, 40)).collect();
    write_rgba("show-desktop", &stack(&show));
    // The orb in the bar: normal, Start menu open, under the pointer, pressed.
    let orb: Vec<Framebuffer> = ["desktop", "startmenu", "orb-hot", "orb-pressed"].iter().map(|n| cut(&capture(n), 0, top, 56, 40)).collect();
    write_rgba("orb", &stack(&orb));
    // The hidden-icons arrow's button (24 wide, the arrow in it, on the end zone): normal, under
    // the pointer, pressed, and (brief 125) while the box of hidden icons is open.
    let arrow: Vec<Framebuffer> = ["desktop", "tray-arrow-hot", "tray-arrow-pressed", "tray-arrow-open"].iter().map(|n| cut(&capture(n), 864, top, 24, 40)).collect();
    write_rgba("tray-arrow-button", &stack(&arrow));
    // The page arrows of a full bar (17 wide, the fade's last 17 columns before the zone at 864):
    // normal (the same on the first and the last page: no state shows which way is left), under
    // the pointer (both arrows light; the capture's pointer covers rows 11..22 of the box's right
    // part, where nothing changes: those rows come from the normal one).
    let page = cut(&capture("task-bar-full"), 847, top, 17, 40);
    let mut page_hot = cut(&capture("task-page-arrows-hot-up"), 847, top, 17, 40);
    for y in 11..23 {
        for x in 0..17 {
            page_hot.set(x, y, page.get(x, y));
        }
    }
    write_rgba("page-arrows", &stack(&[page, page_hot]));
    // At 125%, 150% and 200% (brief 116, step 5): the orb from explorer.exe's own bitmaps 6806,
    // 6807, 6808 (3 states each: normal, under the pointer, pressed), premultiplied here as Windows
    // lays them (each colour times its alpha, rounded: the owner's 150% capture exact, 125% 4
    // pixels off); the hidden-icons arrow from the theme's 1063 (120 DPI) and 1064 (144 DPI), as
    // stored (premultiplied).
    for (id, name) in [(6806u32, "orb-125-pm"), (6807, "orb-150-pm"), (6808, "orb-200-pm")] {
        let mut img = explorer_png(id);
        for p in &mut img.pixels {
            let a = *p >> 24;
            let f = |c: u32| (c * a + 127) / 255;
            *p = (a << 24) | (f((*p >> 16) & 0xFF) << 16) | (f((*p >> 8) & 0xFF) << 8) | f(*p & 0xFF);
        }
        write_rgba(name, &img);
    }
    write_rgba("tray-arrow-120-pm", &theme_image(1063));
    write_rgba("tray-arrow-144-pm", &theme_image(1064));
    // The theme's own: the task button (10 states of 40), the stack edges (3 states of 40).
    write_rgba("task-button-pm", &theme_image(1014));
    write_rgba("stack-edge-pm", &theme_image(1022));
    write_rgba("stack-edge-front-pm", &theme_image(1023));
    // The Start menu (brief 119): the left part's frame and pane (781) and the right column (777);
    // the rest of the menu: `cut_seven_menu_art`.
    write_rgba("menu-left-pm", &theme_image(781));
    write_rgba("menu-right-pm", &theme_image(777));
    // A right-column entry under the pointer: the theme's 803 (73x30, margins 3), premultiplied.
    write_rgba("menu-right-hot-pm", &theme_image(803));
    cut_seven_menu_art();
}

/// The Start menu at every size (brief 119): Windows' own pictures from the theme (premultiplied
/// as stored) and explorer.exe's user tile frames (premultiplied here),
/// and the search box cut per measured scale (its border's gradients are drawn by Windows in code:
/// no theme picture holds them) with its magnifier.
#[test]
#[ignore = "writes art/assets/seven from the owner's Windows 7; run on request"]
fn cut_seven_menu_art() {
    for (id, name) in [
        (771u32, "menu-all-programs-771-pm"),
        (783, "menu-band-783-pm"),
        (769, "menu-band-right-769-pm"),
        (766, "menu-line-766-pm"),
        (762, "menu-separator-762-pm"),
        (795, "menu-row-hot-795-pm"),
        (756, "menu-all-programs-hot-756-pm"),
        (787, "menu-shutdown-787-pm"),
        (767, "menu-shutdown-arrow-767-pm"),
        (768, "menu-shutdown-glyph-96-pm"),
        (789, "menu-shutdown-glyph-120-pm"),
        (790, "menu-shutdown-glyph-144-pm"),
        (757, "menu-all-programs-arrow-96-pm"),
        (758, "menu-all-programs-arrow-120-pm"),
        (773, "menu-all-programs-arrow-144-pm"),
        (775, "menu-submenu-arrow-96-pm"),
        (776, "menu-submenu-arrow-120-pm"),
    ] {
        write_rgba(name, &theme_image(id));
    }
    for (id, name) in [(7013u32, "menu-tile-64-pm"), (7014, "menu-tile-80-pm"), (7015, "menu-tile-96-pm"), (7016, "menu-tile-128-pm")] {
        let mut img = explorer_png(id);
        for p in &mut img.pixels {
            let a = *p >> 24;
            let f = |c: u32| (c * a + 127) / 255;
            *p = (a << 24) | (f((*p >> 16) & 0xFF) << 16) | (f((*p >> 8) & 0xFF) << 8) | f(*p & 0xFF);
        }
        write_rgba(name, &img);
    }
    // (The stock user picture at the tile's sizes is made by GDI+: private/probes/win7-pc/user-picture.ps1.)
    // The search box's magnifier's box at each measured scale (on the box's white). (The box itself:
    // the theme's SearchBox picture since brief 120, step 5: `cut_seven_more_art`.)
    for (q, name, band_top, pane_last) in
        [(4, "startmenu", 674, 258), (5, "dpi125-startmenu", 653, 323), (6, "dpi150-startmenu", 631, 388), (7, "s175-startmenu", 610, 453), (8, "s200-startmenu", 588, 519)]
    {
        let shot = capture(name);
        let box_h = 22 + 27 * (q - 4) / 2;
        let (x0, x1, y0) = (20, pane_last - 15, band_top + 11);
        let h = box_h + 2;
        // The magnifier: the columns with ink right of the hint, inside the border.
        let ink = |x: i32| (y0 + 2..y0 + h - 2).any(|y| rgb(shot.get(x, y)) != 0xFF_FFFF);
        let right = (x0 + 4..x1 - 3).rev().find(|&x| ink(x)).unwrap();
        let mut left = right;
        while ink(left - 1) || ink(left - 2) {
            left -= 1;
        }
        let rows = |y: i32| (left..=right).any(|x| rgb(shot.get(x, y)) != 0xFF_FFFF);
        let top = (y0 + 2..y0 + h - 2).find(|&y| rows(y)).unwrap();
        let bottom = (y0 + 2..y0 + h - 2).rev().find(|&y| rows(y)).unwrap();
        let glass = cut(&shot, left, top, right - left + 1, bottom - top + 1);
        println!("magnifier {q}: {}x{}, {} from the box's right edge, {} below its top", glass.width, glass.height, x1 - left, top - y0);
        // Windows' own picture per DPI: 96, 120 and 144 (175% and 200% show the 144 one, unscaled).
        if q <= 6 {
            write_rgba(&format!("menu-search-glass-{q}"), &glass);
        }
    }
}

/// What the Start menu opens and the bar's other menus at every size (brief 120, step 3): the
/// theme's own pictures, premultiplied as stored.
#[test]
#[ignore = "writes art/assets/seven from the owner's Windows 7; run on request"]
fn cut_seven_more_art() {
    for (id, name) in [
        // All Programs opened in place: Back's arrow per DPI, a row under the pointer (the
        // tree's hot picture), the scroll bar (arrow buttons, their glyphs per size, the track,
        // the thumb, its gripper per DPI).
        (759u32, "menu-back-arrow-96-pm"),
        (760, "menu-back-arrow-120-pm"),
        (774, "menu-back-arrow-144-pm"),
        (603, "menu-list-hot-603-pm"),
        (717, "scroll-button-717-pm"),
        (718, "scroll-glyph-13-pm"),
        (719, "scroll-glyph-16-pm"),
        (720, "scroll-glyph-20-pm"),
        (728, "scroll-track-728-pm"),
        (733, "scroll-thumb-733-pm"),
        (724, "scroll-gripper-96-pm"),
        (725, "scroll-gripper-120-pm"),
        (726, "scroll-gripper-144-pm"),
        // Windows' own popup menus (the Menu class): background, borders, the check and its
        // background per DPI, the gutter, an entry under the pointer, the separator, the
        // submenu arrow.
        (974, "popup-background-974-pm"),
        (975, "popup-border-975-pm"),
        (976, "popup-check-96-pm"),
        (977, "popup-check-120-pm"),
        (978, "popup-check-back-978-pm"),
        (979, "popup-gutter-979-pm"),
        (980, "popup-item-980-pm"),
        (981, "popup-separator-981-pm"),
        (982, "popup-arrow-982-pm"),
        (983, "popup-close-983-pm"),
        (984, "popup-maximize-984-pm"),
        (985, "popup-minimize-985-pm"),
        (986, "popup-restore-986-pm"),
        // A tooltip's face (Tooltip part 1) and Windows 7 Basic's list of a stack's windows
        // (BasicMenuMode::TaskbandExtendedUI part 1) with its entry under the pointer (part 3).
        (881, "tooltip-881-pm"),
        (1045, "stack-list-1045-pm"),
        (1034, "stack-list-hot-1034-pm"),
        // The Start menu's search box (SearchBox part 1, brief 120 step 5: its fourth state).
        (864, "menu-search-box-864-pm"),
    ] {
        write_rgba(name, &theme_image(id));
    }
}

fn write_png(path: &Path, fb: &Framebuffer, zoom: i32) {
    let (w, h) = (fb.width * zoom, fb.height * zoom);
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let data: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| {
        let p = over_straight(0xFFFF_00FF, fb.get(x / zoom, y / zoom));
        [(p >> 16) as u8, (p >> 8) as u8, p as u8]
    }).collect();
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// SHOW="name,width,zoom,out.png": an art file as a picture (straight alpha over magenta).
#[test]
#[ignore = "a probe: writes an art file as a PNG (SHOW=...)"]
fn show() {
    let spec = std::env::var("SHOW").unwrap();
    let p: Vec<&str> = spec.split(',').collect();
    let fb = read_rgba(p[0], p[1].parse().unwrap()).unwrap();
    write_png(Path::new(p[3]), &fb, p[2].parse().unwrap());
}

/// DUMP="capture|theme:<id>|explorer:<id>,x,y,w,h": prints the pixels of a rectangle.
#[test]
#[ignore = "a probe: prints a rectangle of a capture or a picture (DUMP=...)"]
fn dump() {
    let spec = std::env::var("DUMP").expect("DUMP=name,x,y,w,h");
    let parts: Vec<&str> = spec.split(',').collect();
    let img = if let Some(id) = parts[0].strip_prefix("theme:") {
        theme_image(id.parse().unwrap())
    } else if let Some(id) = parts[0].strip_prefix("explorer:") {
        explorer_png(id.parse().unwrap())
    } else {
        capture(parts[0])
    };
    let n: Vec<i32> = parts[1..].iter().map(|s| s.parse().unwrap()).collect();
    println!("{} {}x{}", parts[0], img.width, img.height);
    for y in n[1]..n[1] + n[3] {
        let row: Vec<String> = (n[0]..n[0] + n[2]).map(|x| format!("{:08X}", img.get(x, y))).collect();
        println!("{y:4}: {}", row.join(" "));
    }
}

#[test]
#[ignore = "a probe: which theme picture holds the menu's dark gradient"]
fn probe_find_gradient() {
    let dir = private().join("probes").join("win7-pc").join("theme");
    let mut files: Vec<PathBuf> = Vec::new();
    for sub in ["aero/IMAGE", "explorer/png", "shellstyle"] {
        if let Ok(rd) = std::fs::read_dir(dir.join(sub)) {
            files.extend(rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")));
        }
    }
    let wanted = [0x5C6979u32, 0x454F5B, 0x718294];
    for f in files {
        let img = read_png(&f);
        for x in 0..img.width {
            let col: Vec<u32> = (0..img.height).map(|y| rgb(img.get(x, y))).collect();
            if wanted.iter().all(|w| col.contains(w)) {
                println!("{} {}x{} column {x}", f.display(), img.width, img.height);
                break;
            }
        }
    }
}
