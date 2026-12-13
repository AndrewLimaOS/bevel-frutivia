//! Headless XP folder measurements. Run it alone (`--exact`, one thread), nothing else building:
//! cargo test -p bevel-core --release --lib folder::speed_tests::xp_folder_views -- --ignored --exact --nocapture --test-threads=1

use super::*;
use crate::file_kinds::Kind;
use crate::luna;
use crate::scale::Scale;
use crate::theme::WINXP;
use std::hint::black_box;
use std::time::Instant;

const FILES: usize = 5_000;
const SIZE: (i32, i32) = (1024, 768);
const SAMPLES: usize = 7;

fn folder(mode: ViewMode, fonts: &Fonts) -> FolderWindow {
    let icon = art::small_in(Era::Win2000, true, art::Small::Folder);
    let mut form = FolderWindow::new(Era::Win2000, "Reports", icon.clone(), true, (SIZE.0, SIZE.1 - luna::TALLER));
    form.set_xp(true);
    form.layout(fonts);
    form.show_place("Reports", icon.clone(), true, r"C:\Reports", icon);
    form.set_view_mode(mode);
    let items = (0..FILES)
        .map(|i| {
            let name = format!("Quarterly report {i:04}.txt");
            Item {
                id: format!(r"C:\Reports\{name}"),
                name,
                picture: Picture::Kind(Kind::Ending),
                shortcut: false,
                folder: false,
                type_name: "Text Document".into(),
                size: 2048,
                modified: 0,
            }
        })
        .collect();
    form.set_items(items);
    form.layout(fonts);
    form
}

// One full paint as in the kit's XP host, through the last scaled overlay before the screen copy.
// The form and window frame record icons at different origins.
fn frame(form: &FolderWindow, fonts: &Fonts, whole: i32) -> Framebuffer {
    let (w, h) = form.size_now();
    let mut client = Framebuffer::new(w, h, 0);
    let ((((), records), icons), parts) =
        luna::parts(whole > 1, || luna::with_icons(whole, || luna::record(|| form.paint(&mut client, &WINXP, fonts))));
    let rec = luna::window_frame(records, (w, h)).expect("XP folder frame");
    let dy = rec.taller();
    let mut ops: Vec<_> = parts.into_iter().map(|op| op.moved(0, dy)).collect();
    let mut framed = Framebuffer::new(w, h + dy, 0);
    framed.blit(&client, 0, dy);
    drop(client);
    let (border, caption) = luna::with_icons(whole, || luna::paint(&mut framed, &rec, None, fonts.regular));
    ops.extend(border);
    let scale = Scale::whole(whole);
    let mut out = scale.enlarge(&framed);
    if whole > 1 {
        luna::lay_masters(&mut out, &framed, &ops, scale);
        luna::lay_icons(&mut out, &icons, whole, (0, dy));
        luna::lay_icons(&mut out, &caption, whole, (0, 0));
    }
    out
}

fn measure<T>(operation: &str, mut run: impl FnMut() -> T) {
    // Warm the caches, then count a single operation separately from the timed samples.
    black_box(run());
    let (result, labels) = crate::perf::count_labels(&mut run);
    black_box(result);
    let mut samples = [0; SAMPLES];
    for elapsed in &mut samples {
        let start = Instant::now();
        black_box(run());
        *elapsed = start.elapsed().as_nanos();
    }
    samples.sort_unstable();
    println!("  {operation} labels={labels} median_ns={} samples={SAMPLES}", samples[SAMPLES / 2]);
}

#[test]
#[ignore = "headless performance measurement"]
fn xp_folder_views() {
    luna::use_folder_masters();
    assert!(luna::upscaled());
    let regular = crate::text::stored("Tahoma", 11, false).unwrap();
    let bold = crate::text::stored("Tahoma", 11, true).unwrap();
    let fonts = Fonts { regular: &regular, bold: &bold };
    for mode in [ViewMode::Tiles, ViewMode::Details] {
        for whole in [1, 2] {
            let mut form = folder(mode, &fonts);
            assert_eq!(form.view.items.len(), FILES);
            assert_eq!(form.view_mode(), mode);
            assert_eq!(form.bars(), (true, false));
            let rows = form.rows_area();
            let (x, y) = (rows.x + 16, rows.y + 8);
            assert_eq!(form.hit(x, y), Some(Part::List));
            let (w, h) = form.size_now();
            let mut fb = Framebuffer::new(w, h, 0);
            println!("XP {mode:?} {FILES} files {}x{} logical {whole}x", SIZE.0, SIZE.1);
            // Hit and fit use logical coordinates at either scale. Paint draws into a ready
            // logical buffer. The full frame includes another paint and all XP presentation work.
            measure("hit", || form.hit(black_box(x), black_box(y)));
            measure("fit", || black_box(&mut form).fit());
            measure("paint", || {
                form.paint(&mut fb, &WINXP, &fonts);
                black_box(&fb);
            });
            measure("paint+frame+scale", || frame(&form, &fonts, whole));
        }
    }
}
