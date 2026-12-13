//! Paint's small windows: Flip and Rotate, Custom Zoom, Attributes (`paint_app::dialogs`), the
//! shell's About box, View Bitmap's picture over the whole screen; and File > Set As Wallpaper,
//! which writes background.txt through its own code path and tells the bar (decisions.md, "Paint").

use bevel_core::calculator::dialogs::{About, Part as AboutPart};
use bevel_core::paint_app::dialogs::{BitmapView, PaintDialog, Part};
use bevel_core::paint_app::{art, file};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::{data_dir, log, path_kind};
use bevel_winkit::{look, state_file};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;

use crate::Paint;

/// Flip and Rotate, Custom Zoom or Attributes, above Paint.
pub struct Dialog {
    form: PaintDialog,
}

impl Hosted for Dialog {
    type F = PaintDialog;
    fn form(&self) -> &PaintDialog {
        &self.form
    }
    fn form_mut(&mut self) -> &mut PaintDialog {
        &mut self.form
    }
    fn request_close() {
        kit::close::<Dialog>();
    }
    fn activate(part: Part) {
        match part {
            Part::Ok => {
                // OK does nothing while what is typed makes no answer (Attributes' empty width).
                if let Some(answer) = kit::with::<Dialog, _>(|d| d.form.answer()).flatten() {
                    kit::close::<Dialog>();
                    kit::update::<Paint>(|p| p.form.apply(answer));
                }
            }
            Part::Default => kit::update::<Dialog>(|d| d.form.default_size()),
            Part::Cancel | Part::Close => kit::close::<Dialog>(),
            _ => {}
        }
    }
}

/// About Paint: the shell's About box, as the other programs'.
pub struct AboutBox {
    form: About,
}

impl Hosted for AboutBox {
    type F = About;
    fn form(&self) -> &About {
        &self.form
    }
    fn form_mut(&mut self) -> &mut About {
        &mut self.form
    }
    fn request_close() {
        kit::close::<AboutBox>();
    }
    fn activate(part: AboutPart) {
        if matches!(part, AboutPart::Ok | AboutPart::Close) {
            kit::close::<AboutBox>();
        }
    }
}

/// View Bitmap's whole-screen picture.
pub struct Bitmap {
    form: BitmapView,
}

impl Hosted for Bitmap {
    type F = BitmapView;
    fn form(&self) -> &BitmapView {
        &self.form
    }
    fn form_mut(&mut self) -> &mut BitmapView {
        &mut self.form
    }
    fn request_close() {
        kit::close::<Bitmap>();
    }
    fn activate(_: ()) {}
}

/// Where a dialog of Paint opens: a little in from Paint's window's corner, on its screen.
fn near_paint(w: i32, h: i32) -> (i32, i32) {
    let mut r = RECT::default();
    if let Some(hwnd) = kit::hwnd::<Paint>() {
        // SAFETY: our own window and a local rectangle.
        unsafe { GetWindowRect(hwnd, &mut r) };
    }
    let scale = kit::look_of::<Paint>().map(|l| l.scale).unwrap_or_default();
    crate::on_screen((r.left + scale.at(32), r.top + scale.at(48)), w, h)
}

/// Opens one of the three dialogs.
pub fn dialog(make: impl FnOnce(&bevel_core::paint_app::PaintWindow) -> PaintDialog) {
    let (Some(owner), Some(look)) = (kit::hwnd::<Paint>(), kit::look_of::<Paint>()) else { return };
    let Some(form) = kit::with::<Paint, _>(|p| make(&p.form)) else { return };
    if kit::open_as(Kind::Dialog { owner }, Dialog { form }, look, near_paint).is_none() {
        log("Paint: a dialog could not be shown");
    }
}

/// Help > About Paint.
pub fn about() {
    let (Some(owner), Some(look), Some(era)) = (kit::hwnd::<Paint>(), kit::look_of::<Paint>(), kit::with::<Paint, _>(|p| p.form.era)) else { return };
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: the structure's size is set and the buffer is writable.
    let kib = (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullTotalPhys / 1024);
    let form = About::for_program(era, kib, "Paint", "About Paint", art::icon_in(era, 32));
    if kit::open_as(Kind::Dialog { owner }, AboutBox { form }, look, near_paint).is_none() {
        log("Paint: About could not be shown");
    }
}

/// View > View Bitmap: the picture alone over the whole screen Paint is on, until a click or a key.
pub fn view_bitmap() {
    let (Some(owner), Some(look)) = (kit::hwnd::<Paint>(), kit::look_of::<Paint>()) else { return };
    let Some(picture) = kit::with::<Paint, _>(|p| {
        p.form.drop_selection();
        p.form.picture.clone()
    }) else {
        return;
    };
    let mut r = RECT::default();
    // SAFETY: our own window and a local rectangle.
    unsafe { GetWindowRect(owner, &mut r) };
    let monitor = monitor_of(&r);
    let scale = look.scale;
    let size = (scale.old_cover(monitor.right - monitor.left), scale.old_cover(monitor.bottom - monitor.top));
    let at = (monitor.left, monitor.top);
    if kit::open_as(Kind::Dialog { owner }, Bitmap { form: BitmapView { picture, screen: size } }, look, move |_, _| at).is_none() {
        log("Paint: View Bitmap could not be shown");
    }
}

/// The whole screen nearest `r` (the main screen if it cannot be asked).
fn monitor_of(r: &RECT) -> RECT {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: a valid rectangle and out-pointer.
    if unsafe { GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut info) } == 0 {
        return look::main_screen().0;
    }
    info.rcMonitor
}

/// File > Set As Wallpaper (Tiled / Centered): the look's wallpaper in background.txt becomes the
/// picture's file (98 grays the entries until the picture is saved), then the bar of this copy
/// reads it again and the classic desktop shows it.
pub fn set_as_wallpaper(tiled: bool) {
    let Some((path, era)) = kit::with::<Paint, _>(|p| p.form.path.clone().map(|path| (path, p.form.era))).flatten() else { return };
    // Under XP's bar style the XP style's own wallpaper, never the 2000 look's that Paint draws in
    // (an outside review of 2026-12-12, finding 21).
    let xp = bevel_winkit::look::bar_style() == bevel_core::theme::BarStyle::Xp;
    let file_path = data_dir().join(bevel_core::display::FILE);
    match state_file::change(&file_path, "", |text| file::wallpaper_text(text, era, xp, &path, tiled)) {
        Ok(()) => {
            let look = if xp { "XP" } else { era.title() };
            log(&format!("Paint: set as the {look} wallpaper ({})", if tiled { "tiled" } else { "centered" }));
            if !bevel_winkit::on_top::bar_wallpaper() {
                log("Paint: no bar of this copy runs; the wallpaper shows at its next start");
            }
        }
        Err(e) if state_file::is_read_only(&e) => {}
        Err(e) => log(&format!("Paint: could not save the wallpaper to {}: {e}", path_kind(&file_path))),
    }
}
