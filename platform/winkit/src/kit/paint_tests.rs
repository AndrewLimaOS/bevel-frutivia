//! Exercise the window's real paint path without creating a window or a device context.
use super::*;
use bevel_core::fb::Rect;
use bevel_core::folder::{FolderWindow, art};
use bevel_core::luna;
use bevel_core::theme::{Era, WIN2000, WINXP};

struct TestWindow<F, const SECRET: bool>(F);
type Folder<const SECRET: bool> = TestWindow<FolderWindow, SECRET>;

impl<F: Form + 'static, const SECRET: bool> Hosted for TestWindow<F, SECRET> {
    type F = F;

    fn form(&self) -> &Self::F {
        &self.0
    }

    fn form_mut(&mut self) -> &mut Self::F {
        &mut self.0
    }

    fn activate(_: F::Part) {
        unreachable!()
    }

    fn holds_secret() -> bool {
        SECRET
    }
}

fn folder<const SECRET: bool>(xp: bool, scale: Scale, (w, h): (i32, i32)) -> Host<Folder<SECRET>> {
    if xp {
        luna::use_folder_masters();
    }
    let look = Look {
        theme: if xp { &WINXP } else { &WIN2000 },
        regular: bevel_core::text::stored("Tahoma", 11, false).unwrap(),
        bold: bevel_core::text::stored("Tahoma", 11, true).unwrap(),
        scale,
        aero: None,
    };
    let icon = art::small_in(Era::Win2000, xp, art::Small::Folder);
    let size = (w, h - if xp { luna::TALLER } else { 0 });
    let mut form = FolderWindow::new(Era::Win2000, "Reports", icon.clone(), true, size);
    form.set_xp(xp);
    form.show_place("Reports", icon.clone(), true, "Reports", icon);
    form.status_bar = true;
    form.layout(&look.fonts());
    let host = window(TestWindow(form), look, (w, h));
    assert_eq!(host.luna, xp);
    host
}

fn window<H: Hosted>(hosted: H, look: Look, extent: (i32, i32)) -> Host<H> {
    let mut host = Host {
        hwnd: null_mut(),
        hosted,
        ctl: Controller::default(),
        look,
        caret_on: true,
        modal_owner: null_mut(),
        icons: [null_mut(); 2],
        resizable: true,
        leave_armed: false,
        origin: (0, 0),
        extent,
        luna: false,
        luna_hot: None,
        luna_held: None,
        luna_rec: RefCell::new(None),
        hot_at: None,
        hot_part: None,
        hot_area: None,
        buffers: Default::default(),
        parts: RefCell::new(Vec::new()),
        uses_parts: Cell::new(true),
    };
    host.find_luna();
    host.origin.1 = host.dy();
    host
}

// Compose into independent pictures as a reference for the host's reused storage.
fn full(host: &Host<Folder<false>>) -> Framebuffer {
    let form = host.hosted.form();
    let look = &host.look;
    let (w, h) = form.size();
    let mut client = Framebuffer::new(w, h, 0);
    let whole = look.scale.whole_number().unwrap_or(1);
    let ((((), records), icons), parts) = luna::parts(host.luna && look.scale.quarters() > 4, || {
        luna::with_icons(whole, || luna::record(|| form.paint(&mut client, look.theme, &look.fonts())))
    });
    if !host.luna {
        return look.scale.enlarge(&client);
    }
    let rec = luna::window_frame(records, (w, h)).unwrap();
    let dy = rec.taller();
    let mut framed = Framebuffer::new(w, h + dy, 0);
    framed.blit(&client, 0, dy);
    let mut ops: Vec<_> = parts.into_iter().map(|op| op.moved(0, dy)).collect();
    let (border, caption) = luna::with_icons(whole, || luna::paint(&mut framed, &rec, None, &look.regular));
    ops.extend(border);
    let mut out = look.scale.enlarge(&framed);
    luna::lay_masters(&mut out, &framed, &ops, look.scale);
    luna::lay_icons(&mut out, &icons, whole, (0, dy));
    luna::lay_icons(&mut out, &caption, whole, (0, 0));
    out
}

fn clip(r: Rect) -> RECT {
    RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }
}

fn draw(host: &mut Host<Folder<false>>, screen: &mut Framebuffer, region: Rect, exact: bool) {
    let mut shown = false;
    let mut source = null();
    host.paint(exact, clip(region), |fb, r, x, y| {
        assert!(!shown, "a failed partial paint must not present an intermediate picture");
        shown = true;
        source = fb.pixels.as_ptr();
        screen.blit_part(fb, r, x, y);
    });
    assert!(shown);
    if host.look.scale.whole_number() == Some(1) {
        assert_eq!(source, host.buffers.logical.pixels.as_ptr(), "1x should present the logical picture directly");
        assert!(host.buffers.scaled.pixels.is_empty());
    }
}

#[test]
fn reused_frames_match_separate_pictures_and_keep_their_allocations() {
    for xp in [false, true] {
        for q in [4, 5, 8] {
            let s = Scale::from_quarters(q);
            let mut host = folder::<false>(xp, s, (431, 283));
            let (w, h) = (s.len(431), s.len(283));
            let mut screen = Framebuffer::new(w, h, 0);
            let all = Rect::new(0, 0, w, h);
            draw(&mut host, &mut screen, all, false);
            assert!(screen == full(&host), "first paint at {q}/4, xp {xp}");
            let logical = host.buffers.logical.pixels.as_ptr();
            let scaled = host.buffers.scaled.pixels.as_ptr();
            host.buffers.logical.pixels.fill(0x1234_5678);
            host.buffers.scaled.pixels.fill(0x8765_4321);
            host.hosted.0.title = "New title".into();
            draw(&mut host, &mut screen, all, false);
            assert!(screen == full(&host), "second paint at {q}/4, xp {xp}");
            assert_eq!(logical, host.buffers.logical.pixels.as_ptr());
            assert_eq!(scaled, host.buffers.scaled.pixels.as_ptr());
            // An arbitrary exposure crossing the caption and the client, including a fractional origin.
            screen.pixels.fill(0);
            let part = Rect::new(7, 5, 133, 88);
            draw(&mut host, &mut screen, part, false);
            assert_eq!(screen.get(part.x - 1, part.y), 0, "outside the clip");
            let expected = full(&host);
            for y in part.y..part.bottom() {
                for x in part.x..part.right() {
                    assert_eq!(screen.get(x, y), expected.get(x, y), "({x},{y}) at {q}/4, xp {xp}");
                }
            }
        }
    }
}

#[test]
fn partial_paint_and_fallback_match_a_fresh_window() {
    for q in [4, 7, 8] {
        let s = Scale::from_quarters(q);
        let mut host = folder::<false>(false, s, (431, 283));
        let (w, h) = (s.len(431), s.len(283));
        let mut screen = Framebuffer::new(w, h, 0);
        let all = Rect::new(0, 0, w, h);
        draw(&mut host, &mut screen, all, false);
        assert!(host.buffers.valid);
        let dirty = host.hosted.0.set_help(Some("Selected files".into()));
        let status = host.screen_part(dirty[0]).unwrap();
        host.parts.replace(dirty);
        draw(&mut host, &mut screen, status, true);
        assert!(screen == full(&host), "status only at {q}/4");
        // The status can repaint in isolation, the title cannot. The failed second part
        // must discard the first attempt and present the new complete picture.
        let mut dirty = host.hosted.0.set_help(None);
        host.hosted.0.title = "Updated".into();
        dirty.push(Rect::new(2, 2, 130, 15));
        host.parts.replace(dirty);
        draw(&mut host, &mut screen, all, true);
        assert!(screen == full(&host), "fallback at {q}/4");
    }
}

#[test]
fn a_list_above_or_below_the_form_leaves_no_pixels_behind() {
    use bevel_core::dialog::{Dialog, DialogKind, DialogWindow};
    let look = folder::<false>(false, Scale::from_quarters(5), (320, 240)).look;
    let history = (0..16).map(|i| format!("Command {i}")).collect();
    let mut form = DialogWindow::new(Dialog::new(DialogKind::Run, Era::Win2000), history);
    form.layout(&look.fonts());
    let (w, h) = form.size();
    let mut host = window(TestWindow::<_, false>(form), look, (w, h));
    for bottom in [Some(i32::MAX), None, Some(1), None] {
        let form = &mut host.hosted.0;
        if let Some(limit) = bottom {
            form.screen_bottom = limit;
            form.open_list();
        } else {
            form.close_list(false);
        }
        let b = bounds(form, 0);
        host.origin = (-b.x, -b.y);
        host.extent = (b.w, b.h);
        let look = &host.look;
        let mut client = Framebuffer::new(w, h, 0);
        form.paint(&mut client, look.theme, &look.fonts());
        let mut logical = Framebuffer::new(b.w, b.h, 0);
        logical.blit(&client, -b.x, -b.y);
        if let Some(d) = form.drop_rect() {
            let mut list = Framebuffer::new(d.w, d.h, 0);
            form.paint_drop(&mut list, look.theme, &look.fonts());
            logical.blit(&list, d.x - b.x, d.y - b.y);
        }
        let expected = look.scale.enlarge(&logical);
        let all = Rect::new(0, 0, expected.width, expected.height);
        let mut screen = Framebuffer::new(expected.width, expected.height, 0);
        host.paint(false, clip(all), |fb, r, x, y| screen.blit_part(fb, r, x, y));
        assert!(screen == expected);
        assert_eq!(host.buffers.valid, bottom.is_none());
    }
}

#[test]
fn a_small_exposure_keeps_capacity_but_restoring_a_large_window_releases_it() {
    let mut host = folder::<false>(false, Scale::whole(2), (960, 640));
    let render = |host: &mut Host<Folder<false>>, r: Rect| {
        host.paint(false, clip(r), |_, _, _, _| {});
        (host.buffers.logical.pixels.capacity(), host.buffers.scaled.pixels.capacity())
    };
    let large = render(&mut host, Rect::new(0, 0, 1920, 1280));
    assert_eq!(large, render(&mut host, Rect::new(12, 9, 1, 8)));
    host.extent = (320, 220);
    host.hosted.0.resize(host.extent, false);
    let all = Rect::new(0, 0, 640, 440);
    let small = render(&mut host, all);
    assert!(small.0 < large.0 && small.1 < large.1);
    assert_eq!(small, render(&mut host, all));
}

#[test]
fn sensitive_paints_keep_no_storage_even_after_a_clip() {
    for q in [4, 7, 8] {
        let s = Scale::from_quarters(q);
        let mut host = folder::<true>(false, s, (431, 283));
        for region in [Rect::new(0, 0, s.len(431), s.len(283)), Rect::new(3, 5, 73, 47)] {
            let mut shown = false;
            host.paint(false, clip(region), |fb, _, _, _| shown = !fb.pixels.is_empty());
            assert!(shown);
            assert!(!host.buffers.valid);
            assert_eq!(host.buffers.logical.pixels.capacity(), 0);
            assert_eq!(host.buffers.scaled.pixels.capacity(), 0);
        }
    }
}

#[test]
fn minimized_or_hidden_windows_keep_no_pictures_and_paint_the_same_after() {
    let held = |host: &Host<Folder<false>>| host.buffers.held();
    for xp in [false, true] {
        for q in [4, 8] {
            let s = Scale::from_quarters(q);
            let mut host = folder::<false>(xp, s, (431, 283));
            let (w, h) = (s.len(431), s.len(283));
            let all = Rect::new(0, 0, w, h);
            let mut before = Framebuffer::new(w, h, 0);
            draw(&mut host, &mut before, all, false);
            assert!(held(&host) > 0, "a shown window keeps its picture at {q}/4, xp {xp}");
            for (msg, wparam, lparam) in [
                (WM_SIZE, SIZE_MINIMIZED as WPARAM, 0),
                (WM_SHOWWINDOW, 0, 0),
            ] {
                host.message(msg, wparam, lparam);
                assert_eq!(held(&host), 0, "message {msg:#x} at {q}/4, xp {xp}");
                assert!(!host.buffers.valid);
                assert!(host.parts.borrow().is_empty());
                if msg == WM_SIZE {
                    host.message(WM_SIZE, SIZE_RESTORED as WPARAM, ((h as LPARAM) << 16) | w as LPARAM);
                } else {
                    host.message(WM_SHOWWINDOW, 1, 0);
                }
                let mut after = Framebuffer::new(w, h, 0);
                draw(&mut host, &mut after, all, false);
                assert!(after == before, "same pixels after message {msg:#x} at {q}/4, xp {xp}");
                assert!(held(&host) > 0);
            }
        }
    }
}

#[test]
#[ignore = "headless kit frame cost"]
fn frame_cost() {
    use std::hint::black_box;
    use std::time::Instant;
    for n in [1, 2] {
        let mut host = folder::<false>(true, Scale::whole(n), (1920, 1080));
        let all = clip(Rect::new(0, 0, 1920 * n, 1080 * n));
        let mut paint = |fresh| {
            if fresh {
                host.buffers = Default::default();
            }
            let start = Instant::now();
            host.paint(false, all, |fb, _, _, _| {
                black_box(&fb.pixels);
            });
            start.elapsed().as_nanos()
        };
        paint(false);
        let mut samples = [[0; 7]; 2];
        let [fresh, reused] = &mut samples;
        for (a, b) in fresh.iter_mut().zip(reused) {
            *a = paint(true);
            *b = paint(false);
        }
        for row in &mut samples {
            row.sort_unstable();
        }
        println!("XP 1920x1080 logical {n}x fresh_ns={} reused_ns={} samples=7", samples[0][3], samples[1][3]);
    }
}
