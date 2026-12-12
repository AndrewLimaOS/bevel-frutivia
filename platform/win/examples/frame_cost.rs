//! What one frame of the 7 bar costs, part by part, at a 2560-pixel-wide screen: the
//! magnifier's read of the screen behind it, the glass's blur, the bar's drawing and enlarging,
//! and the frame clock's pace (`DwmFlush`, `frame.rs`) next to a 15 ms `SetTimer`'s. Reads the screen only
//! (an unshown magnifier); clicks and moves nothing. `cargo run --release --example frame_cost`.

use bevel_core::fb::{Framebuffer, Icon};
use bevel_core::paint::{self, Bar, Pinned, Task, TaskState};
use bevel_core::text::Fonts;
use bevel_core::seven::glass;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Magnification::{
    MAGIMAGEHEADER, MagInitialize, MagSetImageScalingCallback, MagSetWindowSource, WC_MAGNIFIER,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, GetMessageW, KillTimer, MSG, SetTimer, WM_TIMER, WS_CHILD, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};

const W: i32 = 2560;
const H: i32 = 40;

/// The process's processor time so far (user and kernel), in ms.
fn cpu() -> f64 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let mut t = [FILETIME::default(); 4];
    // SAFETY: four out-parameters of the right type.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut t[0], &mut t[1], &mut t[2], &mut t[3]) };
    let ms = |f: FILETIME| ((u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)) as f64 / 10_000.0;
    ms(t[2]) + ms(t[3])
}

fn time(name: &str, runs: u32, mut f: impl FnMut()) {
    f();
    let (t, c) = (Instant::now(), cpu());
    for _ in 0..runs {
        f();
    }
    let per = |x: f64| x / f64::from(runs);
    println!("{name:<40} {:>7.2} ms, processor {:>6.2} ms", per(t.elapsed().as_secs_f64() * 1000.0), per(cpu() - c));
}

unsafe extern "system" fn shown(
    _: HWND,
    _: *mut core::ffi::c_void,
    _: MAGIMAGEHEADER,
    _: *mut core::ffi::c_void,
    _: MAGIMAGEHEADER,
    _: RECT,
    _: RECT,
    _: windows_sys::Win32::Graphics::Gdi::HRGN,
) -> windows_sys::core::BOOL {
    1
}

fn pace(name: &str, frames: u32, mut wait: impl FnMut()) {
    let mut gaps = Vec::new();
    let mut last = Instant::now();
    for _ in 0..frames {
        wait();
        gaps.push(last.elapsed());
        last = Instant::now();
    }
    gaps.sort();
    let mean = gaps.iter().sum::<Duration>() / frames;
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    println!("{name:<40} mean {:.2} ms, median {:.2}, worst {:.2}", ms(mean), ms(gaps[gaps.len() / 2]), ms(gaps[gaps.len() - 1]));
}

fn main() {
    let theme = &bevel_core::theme::WIN7;
    let font = |bold| bevel_core::text::stored(theme.font_face, theme.font_px, bold).expect("7's font").with_period_glyphs();
    let (regular, bold) = (font(false), font(true));
    let fonts = Fonts { regular: &regular, bold: &bold };
    let icon = |s| Icon { width: s, height: s, pixels: vec![0xFF33_6699; (s * s) as usize] };
    let behind = Framebuffer::new(W + 2 * glass::REACH_X, H + glass::REACH_Y, 0xFF40_8040);
    let color = glass::Colorization::default();
    let n = 8;
    let bar = Bar {
        tasks: (0..n).map(|i| Task { title: format!("Window {i}"), icon: Some(icon(16)), state: TaskState::Normal }).collect(),
        pinned: (0..n).map(|i| Pinned { icon: Some(icon(32)), task: Some(i) }).collect(),
        big_icons: (0..n).map(|_| Some(icon(32))).collect(),
        tray: (0..5).map(|_| Some(icon(16))).collect(),
        clock: "3:45 PM".into(),
        date: "12/10/2026".into(),
        seven_glass: Some(glass::glass(&behind, glass::REACH_X, 0, W, H, &color)),
        ..Bar::default()
    };
    println!("7 bar, {W}x{H}, {n} slots:");
    time("glass blur (glass::glass)", 20, || drop(glass::glass(&behind, glass::REACH_X, 0, W, H, &color)));
    time("reflection (glass::reflect)", 20, || {
        let mut g = Framebuffer::new(W, H, 0xFF00_0000);
        glass::reflect(&mut g, 0, 1400, W, 1440);
    });
    time("bar drawing (paint::paint_bar)", 20, || {
        let mut fb = Framebuffer::new(W, H, 0);
        paint::paint_bar(&mut fb, theme, &fonts, &bar);
    });
    let one = Framebuffer::new(W, H, 0);
    time("enlarge at size 1", 20, || drop(bevel_core::scale::Scale::from_quarters(4).enlarge(&one)));
    time("frame compare (Framebuffer ==)", 20, || assert!(behind == behind.clone()));
    // SAFETY: an unshown host and a magnifier made for this read; the callback answers inside the call.
    unsafe {
        if MagInitialize() == 0 {
            println!("magnifier: could not start");
            return;
        }
        let module = GetModuleHandleW(null());
        let stat: Vec<u16> = "Static\0".encode_utf16().collect();
        let host = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW, stat.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), module, null());
        let (w, h) = (W + 2 * glass::REACH_X, H + glass::REACH_Y);
        let mag = CreateWindowExW(0, WC_MAGNIFIER, null(), WS_CHILD | WS_VISIBLE, 0, 0, w, h, host, null_mut(), module, null());
        MagSetImageScalingCallback(mag, Some(shown));
        let source = RECT { left: 0, top: 1440 - h, right: w, bottom: 1440 };
        time("magnifier read (MagSetWindowSource)", 60, || {
            MagSetWindowSource(mag, source);
        });
        // The read paced at a 60 Hz screen's frames: is its time waiting, or work?
        time("magnifier read, one per 16.7 ms", 60, || {
            let t = Instant::now();
            MagSetWindowSource(mag, source);
            std::thread::sleep(Duration::from_micros(16_667).saturating_sub(t.elapsed()));
        });
        time("magnifier made, read once, destroyed", 10, || {
            let m = CreateWindowExW(0, WC_MAGNIFIER, null(), WS_CHILD | WS_VISIBLE, 0, 0, w, h, host, null_mut(), module, null());
            MagSetImageScalingCallback(m, Some(shown));
            MagSetWindowSource(m, source);
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(m);
        });
        pace("pace: DwmFlush", 120, || {
            DwmFlush();
        });
        // The frame clock's pace (`frame.rs`): the screen's frames, at least 12 ms apart.
        let mut last = Instant::now();
        pace("pace: frame clock", 120, || {
            while {
                DwmFlush();
                last.elapsed() < Duration::from_millis(12)
            } {}
            last = Instant::now();
        });
        SetTimer(host, 1, 15, None);
        pace("pace: SetTimer 15 ms", 120, || {
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                let tick = msg.message == WM_TIMER;
                DispatchMessageW(&msg);
                if tick {
                    break;
                }
            }
        });
        KillTimer(host, 1);
    }
}
