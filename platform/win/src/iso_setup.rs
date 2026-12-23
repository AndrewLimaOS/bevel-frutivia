//! The ISO request on Windows (Athrio, 2026-12-19: "não está pedindo
//! ISO para extrair. Tem que pedir a ISO para extrair."). The core
//! model and painting stood since lot 12 (`bevel_core::iso_request`)
//! but only Linux wired it; the Windows host never asked, so an era
//! without a pack silently ran reduced and read as unfaithful.
//!
//! Now: at the bar's start, when some era has no pack and the person
//! has not answered yet (no `iso-setup-done` marker in the data
//! folder), this window asks for the ISOs era by era — a file picker
//! per era — explains that the faithful artwork comes from their own
//! ISO, read only, nothing sent anywhere, builds each pack locally
//! with the embedded extractor (it hashes the ISO before and after
//! and refuses a changed medium), and remembers the answer. Without
//! an ISO an era still runs, named plainly as the reduced mode; it
//! never presents itself as faithful. No password is ever asked.

use std::sync::Mutex;

use bevel_core::era_assets::PackEra;
use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::iso_request::{self, Action, Request};
use bevel_core::kit::{Effect, Form, Press};
use bevel_core::text::Fonts;
use bevel_core::theme::Theme;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OPENFILENAMEW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IsIconic, IsZoomed, PostMessageW, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, ShowWindow,
};

use crate::bar::BAR_HWND;
use crate::kit::{self, Hosted};
use crate::log::{data_dir, log};
use crate::util::take_focus;

/// The extractor, embedded so the pack builds with no other file.
const EXTRACTOR: &str = include_str!("../../../tools/dev/extract-era-assets.py");


pub fn ready_eras() -> Vec<PackEra> {
    iso_request::ERAS
        .into_iter()
        .filter(|era| crate::era_assets::pack_root().join(era.dir()).join("manifest.txt").is_file())
        .collect()
}

/// Ready packs the person switched off in the request (unticked): the
/// pack stays on disk, a `disabled` marker beside its manifest keeps
/// every loader from using it until it is ticked again.
pub fn switched_off_eras() -> Vec<PackEra> {
    ready_eras()
        .into_iter()
        .filter(|era| crate::era_assets::pack_root().join(era.dir()).join("disabled").is_file())
        .collect()
}

/// Applies the ticked selection to the packs that stand: ticked ready
/// packs lose any `disabled` marker, unticked ready packs gain one.
/// Nothing is deleted; the era runs reduced until ticked again.
fn apply_selection(request: &Request) {
    for era in iso_request::ERAS {
        let marker = crate::era_assets::pack_root().join(era.dir()).join("disabled");
        if request.is_included(era) {
            let _ = std::fs::remove_file(&marker);
        } else if crate::era_assets::pack_root().join(era.dir()).join("manifest.txt").is_file() {
            let _ = std::fs::write(
                &marker,
                "switched off in Add ISOs; tick the era there to use this pack again\n",
            );
        }
    }
    crate::era_assets::forget();
    bevel_winkit::era_pack::forget();
}

/// Whether the request still stands: some era has no pack and the
/// person has not answered it yet.
pub fn stands() -> bool {
    !data_dir().join("iso-setup-done").is_file() && Request::new(&ready_eras()).needed()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Browse(usize),
    Toggle(usize),
    Activate(usize),
    Primary,
    WithoutAny,
    TitleMinimize,
    TitleMaximize,
    TitleClose,
}

pub struct IsoForm {
    request: Request,
    focus: Part,
    pressed: Option<Part>,
    /// The window's size now (it can be maximized and drag-resized;
    /// the picture follows, `iso_request::layout`).
    size: (i32, i32),
    maximized: bool,
    active: bool,
}

impl IsoForm {
    fn new() -> IsoForm {
        IsoForm {
            request: Request::with_switched_off(&ready_eras(), &switched_off_eras()),
            focus: Part::Primary,
            pressed: None,
            size: iso_request::DEFAULT_SIZE,
            maximized: false,
            active: true,
        }
    }
    fn layout(&self) -> iso_request::Layout {
        iso_request::layout(&self.request, iso_request::content_rect(self.size, self.maximized))
    }
    fn title_button(&self, part: Part) -> Option<bevel_core::window::TitleButton> {
        use bevel_core::window::TitleButton;
        match part {
            Part::TitleMinimize => Some(TitleButton::Minimize),
            Part::TitleMaximize => Some(TitleButton::Maximize),
            Part::TitleClose => Some(TitleButton::Close),
            _ => None,
        }
    }
}

impl Form for IsoForm {
    type Part = Part;
    fn title(&self) -> &str {
        "Bring your Windows ISOs"
    }
    fn size(&self) -> (i32, i32) {
        self.size
    }
    fn layout(&mut self, _fonts: &Fonts) {}
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        // The era frame with its caption buttons round the picture
        // (Athrio, 2026-12-22): classic in the classic looks, Luna
        // under XP, Aero glass under Vista/7 (the host composes
        // those over this classic frame).
        let pressed = self.pressed.and_then(|part| self.title_button(part));
        iso_request::paint_window(fb, theme, fonts, &self.request, &self.layout(), self.active, pressed, self.maximized);
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        for (button, rect) in iso_request::title_buttons(self.size, self.maximized) {
            if rect.contains(x, y) {
                use bevel_core::window::TitleButton;
                return Some(match button {
                    TitleButton::Minimize => Part::TitleMinimize,
                    TitleButton::Maximize => Part::TitleMaximize,
                    _ => Part::TitleClose,
                });
            }
        }
        match self.layout().hit(&self.request, x, y) {
            Action::Browse(era) => iso_request::ERAS.iter().position(|e| *e == era).map(Part::Browse),
            Action::Toggle(era) => iso_request::ERAS.iter().position(|e| *e == era).map(Part::Toggle),
            Action::Activate(era) => iso_request::ERAS.iter().position(|e| *e == era).map(Part::Activate),
            Action::None => None,
            Action::ContinueReduced => Some(Part::WithoutAny),
            _ => Some(Part::Primary),
        }
    }
    fn title_rows(&self) -> std::ops::Range<i32> {
        let frame = bevel_core::window::sizable_border(self.maximized);
        frame..frame + bevel_core::window::CAPTION_H
    }
    fn set_active(&mut self, active: bool) {
        self.active = active;
    }
    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        // A double-click on the caption (not on its buttons) maximizes
        // or restores, as every Windows program window does.
        if self.title_rows().contains(&y) && self.hit(x, y).is_none() {
            Some(vec![Effect::Activate(Part::TitleMaximize)])
        } else {
            None
        }
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        let layout = self.layout();
        match part {
            Part::Browse(i) => layout.rows.get(i).map(|(_, _, b, _)| *b),
            Part::Toggle(i) => layout.rows.get(i).map(|(_, _, _, t)| *t),
            Part::Activate(i) => layout.rows.get(i).map(|(_, r, _, _)| *r),
            Part::Primary => Some(layout.primary),
            Part::WithoutAny => Some(layout.without_any),
            Part::TitleMinimize | Part::TitleMaximize | Part::TitleClose => {
                let want = self.title_button(part)?;
                iso_request::title_buttons(self.size, self.maximized)
                    .into_iter()
                    .find(|(button, _)| *button == want)
                    .map(|(_, rect)| rect)
            }
        }
    }
    fn enabled(&self, _part: Part) -> bool {
        true
    }
    fn focus(&self) -> Part {
        self.focus
    }
    fn set_focus(&mut self, part: Part) {
        self.focus = part;
    }
    fn tab_stops(&self) -> Vec<Part> {
        let mut stops: Vec<Part> = Vec::new();
        for i in 0..iso_request::ERAS.len() {
            stops.push(Part::Toggle(i));
            stops.push(Part::Browse(i));
        }
        stops.push(Part::Primary);
        stops.push(Part::WithoutAny);
        stops
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }
    fn show_keys(&mut self) {}
    fn enter(&self) -> Part {
        Part::Primary
    }
    fn escape(&self) -> Part {
        Part::TitleClose
    }
    fn access(&mut self, _ch: char) -> Vec<Effect<Part>> {
        Vec::new()
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        vec![Effect::Activate(self.focus)]
    }
    fn press(&mut self, part: Option<Part>, _x: i32, _y: i32) -> Press<Part> {
        match part {
            Some(part) => Press::Hold(part),
            None => Press::Nothing,
        }
    }
}

pub struct IsoHost {
    form: IsoForm,
}

impl Hosted for IsoHost {
    type F = IsoForm;
    fn form(&self) -> &IsoForm {
        &self.form
    }
    fn form_mut(&mut self) -> &mut IsoForm {
        &mut self.form
    }
    fn activate(part: Part) {
        match part {
            Part::Browse(i) => browse(iso_request::ERAS[i]),
            Part::Toggle(i) => {
                let era = iso_request::ERAS[i];
                kit::update::<IsoHost>(|h| h.form.request.toggle(era));
            }
            Part::Activate(i) => {
                let era = iso_request::ERAS[i];
                kit::update::<IsoHost>(|h| h.form.request.activate(era));
            }
            Part::Primary => primary(),
            Part::WithoutAny => without_any(),
            // The essential window buttons (Athrio, 2026-12-22).
            // Minimize goes to the taskbar (the window is a program
            // window now, with its task button); Maximize/Restore
            // toggles, the picture following the size. Close is
            // Cancel: nothing is applied -- no selection written, no
            // pack switched off, the bar left as it stands.
            Part::TitleMinimize => {
                if let Some(hwnd) = kit::hwnd::<IsoHost>() {
                    // SAFETY: our own window.
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
            }
            Part::TitleMaximize => kit::toggle_maximize::<IsoHost>(),
            Part::TitleClose => finish(),
        }
    }
    fn request_close() {
        finish();
    }
    fn resized(&mut self, size: (i32, i32), maximized: bool) {
        self.form.size = size;
        self.form.maximized = maximized;
    }
    fn minimum_size(&self) -> (i32, i32) {
        iso_request::MIN_SIZE
    }
}

/// The bar's look changed while the selector stands open (the active
/// era applying as its pack lands, a theme change): the frame takes
/// the new era's dress at once, keeping the window's place, size and
/// maximized/minimized state.
pub fn look_changed() {
    let Some(hwnd) = kit::hwnd::<IsoHost>() else { return };
    // SAFETY: our own window; plain state queries.
    let maximized = unsafe { IsZoomed(hwnd) } != 0;
    let mut rect = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: our own window and valid out-pointers. A minimized
    // window stands far off the screen; its normal place is what
    // must be kept.
    unsafe {
        if IsIconic(hwnd) != 0 {
            let mut placement = windows_sys::Win32::UI::WindowsAndMessaging::WINDOWPLACEMENT {
                length: size_of::<windows_sys::Win32::UI::WindowsAndMessaging::WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowPlacement(hwnd, &mut placement);
            rect = placement.rcNormalPosition;
        } else {
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut rect);
        }
    }
    kit::retheme::<IsoHost>(|_, _| (rect.left, rect.top));
    if maximized {
        // Retheming moved the window to its form's size; put the
        // maximized state back (the resize that follows tells the
        // form its size again).
        // SAFETY: our own window.
        unsafe { ShowWindow(hwnd, SW_MAXIMIZE) };
    }
}

/// Eras whose pack predates what the real components need: Vista/7
/// without the DUI70 import rename (the real Explorer then dies in
/// InitProcessPriv and falls back recreated -- Athrio's 2026-12-23
/// test), or XP/Vista/7 without tray-real (the real tray components
/// cannot open). A pack that stands but is stale is not faithful.
pub fn stale_eras() -> Vec<PackEra> {
    ready_eras()
        .into_iter()
        .filter(|era| {
            let dir = crate::era_assets::pack_root().join(era.dir());
            let tray_stale = matches!(era, PackEra::Xp | PackEra::Vista | PackEra::Seven)
                && !dir.join("tray-real").join("tray-manifest.txt").is_file();
            let explorer_stale = matches!(era, PackEra::Vista | PackEra::Seven)
                && std::fs::read_to_string(
                    dir.join("explorer-real").join("explorer-manifest.txt"),
                )
                .map(|m| {
                    !m.lines()
                        .find(|l| l.starts_with("@renamed-imports"))
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .contains("dui70")
                })
                .unwrap_or(true);
            // Caption bitmaps (Athrio, 2026-12-23): a Vista/7 pack
            // without caption/close-alone-active in its manifest
            // predates caption extraction and its windows would wear
            // code-drawn buttons -- stale, re-mounted like the rest.
            let caption_stale = matches!(era, PackEra::Vista | PackEra::Seven)
                && !std::fs::read_to_string(dir.join("manifest.txt"))
                    .map(|m| m.contains("caption/close-alone-active ="))
                    .unwrap_or(true);
            tray_stale || explorer_stale || caption_stale
        })
        .collect()
}

/// The ISO path remembered for an era, when the file still stands.
fn remembered_iso(era: PackEra) -> Option<String> {
    let path = std::fs::read_to_string(
        data_dir().join(format!("iso-path-{}.txt", era.dir())),
    )
    .ok()?;
    let path = path.trim().to_string();
    std::path::Path::new(&path).is_file().then_some(path)
}

/// Opens the request when it stands (the bar's start, after the
/// welcome). An open one comes forward. A stale pack (above) is
/// re-mounted by itself from the remembered ISO when possible;
/// when the ISO is not remembered, the request opens impossible to
/// miss, naming the reason -- never a silent recreated fallback.
pub fn maybe_open() {
    let stale = stale_eras();
    if !stale.is_empty() {
        let mut rebuilt = Vec::new();
        let mut ask = Vec::new();
        for era in stale {
            match remembered_iso(era) {
                Some(iso) => rebuilt.push((era, iso)),
                None => ask.push(era),
            }
        }
        if !rebuilt.is_empty() {
            log(&format!(
                "ISO request: stale pack(s) {} predate the real Explorer/tray                  extraction; re-mounting automatically from the remembered ISO",
                rebuilt.iter().map(|(e, _)| e.dir()).collect::<Vec<_>>().join(", ")
            ));
            let spawned = bevel_winkit::worker::spawn("iso-packs-stale", move || {
                for (era, iso) in rebuilt {
                    let outcome = build_one(era, &iso);
                    RESULTS.lock().unwrap_or_else(|e| e.into_inner()).push((era, outcome));
                    let bar = BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
                    if !bar.is_null() {
                        // SAFETY: posting to our own bar window.
                        unsafe { PostMessageW(bar, crate::bar::WM_BAR_ISO.id(), 1, 0) };
                    }
                }
            });
            if let Err(e) = spawned {
                log(&format!("ISO request: the stale-pack builder could not start ({e})"));
            }
        }
        if !ask.is_empty() {
            log(&format!(
                "ISO request: stale pack(s) {} predate the real Explorer/tray                  extraction and their ISO is not remembered; opening Add ISOs                  so the era ISO is picked again -- until then the real                  Explorer/tray cannot stand and any recreated window is a                  named fallback, not the real thing",
                ask.iter().map(|e| e.dir()).collect::<Vec<_>>().join(", ")
            ));
            open_always();
            return;
        }
    }
    if stands() {
        open_always();
    }
}

/// Opens the request at any time (Athrio, 2026-12-21: the bar's right-click menu
/// and Bevel95 Settings' ISOs page), even after the first-run answer was
/// remembered. Existing packs stand; picking an era's ISO again rebuilds only
/// that era's pack. An open one comes forward.
pub fn open_always() {
    if let Some(hwnd) = kit::hwnd::<IsoHost>() {
        // Minimized to the taskbar: asking for it again brings it back.
        // SAFETY: our own window.
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
        }
        take_focus(hwnd);
        return;
    }
    if let Some(hwnd) = kit::open_resizable_program(IsoHost { form: IsoForm::new() }, placed) {
        take_focus(hwnd);
        log("ISO request: opened (add or replace an era's ISO; without its ISO that era runs reduced)");
    }
}

/// The ISOs page's per-era button: the request, straight into that era's picker.
pub fn open_for_era(era: PackEra) {
    open_always();
    if kit::hwnd::<IsoHost>().is_some() {
        browse(era);
    }
}

fn placed(w: i32, h: i32) -> (i32, i32) {
    // The middle of the primary screen's work area, as the welcome.
    let mut area = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: plain query with a valid out-pointer.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
            windows_sys::Win32::UI::WindowsAndMessaging::SPI_GETWORKAREA,
            0,
            (&mut area as *mut windows_sys::Win32::Foundation::RECT).cast(),
            0,
        );
    }
    let x = area.left + ((area.right - area.left - w) / 2).max(0);
    let y = area.top + ((area.bottom - area.top - h) / 2).max(0);
    (x, y)
}

fn browse(era: PackEra) {
    let Some(owner) = kit::hwnd::<IsoHost>() else { return };
    let filter: Vec<u16> = "ISO images\0*.iso\0All Files\0*.*\0\0".encode_utf16().collect();
    let mut file = [0u16; 1024];
    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_HIDEREADONLY,
        ..Default::default()
    };
    // SAFETY: a fully initialized struct whose buffers outlive the call.
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
        return;
    }
    let len = file.iter().position(|&c| c == 0).unwrap_or(0);
    let path = String::from_utf16_lossy(&file[..len]);
    log(&format!("ISO request: {} ISO chosen", era.dir()));
    kit::update::<IsoHost>(|h| h.form.request.choose(era, path));
}

/// What the bar must do after the selection: wear the active era at
/// once, or just reload the current era (every pack switched off).
/// Athrio, 2026-12-22: choosing ISOs and continuing changed nothing,
/// because Continue only wrote `disabled` markers and closed, and a
/// built pack only repainted whatever era already stood. Now the
/// active era is handed to the bar, which switches the whole look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apply {
    Era(PackEra),
    Reload,
}

static PENDING_APPLY: Mutex<Option<Apply>> = Mutex::new(None);

/// The bar takes the pending application (`WM_BAR_ISO`, wparam 2).
pub fn take_apply() -> Option<Apply> {
    PENDING_APPLY.lock().unwrap_or_else(|e| e.into_inner()).take()
}

fn ask_apply(apply: Apply) {
    *PENDING_APPLY.lock().unwrap_or_else(|e| e.into_inner()) = Some(apply);
    let bar = BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
    if !bar.is_null() {
        // SAFETY: posting to our own bar window.
        unsafe { PostMessageW(bar, crate::bar::WM_BAR_ISO.id(), 2, 0) };
    }
}

/// Build results from the worker thread, taken on the bar's thread
/// (`poll`, posted as `WM_BAR_ISO`).
static RESULTS: Mutex<Vec<(PackEra, Result<(), String>)>> = Mutex::new(Vec::new());

fn primary() {
    let action = kit::with::<IsoHost, _>(|h| h.form.request.primary());
    match action {
        Some(Action::Build) => build(),
        Some(Action::Continue) => {
            // Go with the ticked ISOs, even just one: unticked packs
            // switch off, ticked ones stand.
            if let Some(request) = kit::with::<IsoHost, _>(|h| h.form.request.clone()) {
                apply_selection(&request);
                log(&format!(
                    "ISO request: continuing with {} selected ISO(s)",
                    request.selected_count()
                ));
                // The active era takes over the whole desktop at once:
                // bar, menu, classic desktop with its wallpaper,
                // windows, tray, sounds, cursors, Aero (Vista/7).
                if let Some(era) = request.active_era() {
                    log(&format!("ISO request: {} is the active era; applying it now", era.dir()));
                    ask_apply(Apply::Era(era));
                }
            }
            finish();
        }
        _ => without_any(),
    }
}

/// The separate road: no ISO at all. Every pack switches off (nothing
/// is deleted) and every era runs reduced until ticked again.
fn without_any() {
    let mut request = Request::new(&ready_eras());
    for era in iso_request::ERAS {
        if request.is_included(era) {
            request.toggle(era);
        }
    }
    apply_selection(&request);
    log("ISO request: continuing without any ISO (reduced mode in every era)");
    ask_apply(Apply::Reload);
    finish();
}

fn build() {
    if let Some(request) = kit::with::<IsoHost, _>(|h| h.form.request.clone()) {
        apply_selection(&request);
    }
    let chosen: Vec<(PackEra, String)> = kit::with::<IsoHost, _>(|h| {
        h.form.request.chosen().into_iter().map(|(e, p)| (e, p.to_string())).collect()
    })
    .unwrap_or_default();
    if chosen.is_empty() {
        finish();
        return;
    }
    kit::update::<IsoHost>(|h| {
        for (era, _) in &chosen {
            h.form.request.building(*era);
        }
    });
    let spawned = bevel_winkit::worker::spawn("iso-packs", move || {
        for (era, iso) in chosen {
            let outcome = build_one(era, &iso);
            RESULTS.lock().unwrap_or_else(|e| e.into_inner()).push((era, outcome));
            let bar = BAR_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
            if !bar.is_null() {
                // SAFETY: posting to our own bar window.
                unsafe { PostMessageW(bar, crate::bar::WM_BAR_ISO.id(), 1, 0) };
            }
        }
    });
    if let Err(e) = spawned {
        log(&format!("ISO request: the pack builder could not start ({e})"));
    }
}

/// One pack, built locally from the person's ISO by the embedded
/// extractor (read only; it hashes the ISO before and after).
///
/// Athrio's real test, 2026-12-21: 98/XP built, 3.11 and 7 showed a bare
/// "extractor exited with exit code: 1", 95 "nothing extracted", Vista a
/// raw UDF ValueError. The extractor now always ends stderr with one
/// clear `ERROR: ...` sentence; this host keeps the whole run (stdout +
/// stderr, every per-file failure and any traceback) in
/// `iso-build-<era>.log` in the data folder, which DIAGNOSTICO.bat shows,
/// and the window gets the clear sentence -- never the exit code alone.
fn build_one(era: PackEra, iso: &str) -> Result<(), String> {
    let root = crate::era_assets::pack_root();
    std::fs::create_dir_all(&root).map_err(|e| format!("cannot make the assets folder: {e}"))?;
    let script = data_dir().join("extract-era-assets.py");
    std::fs::write(&script, EXTRACTOR).map_err(|e| format!("cannot write the extractor: {e}"))?;
    let log_path = data_dir().join(format!("iso-build-{}.log", era.dir()));
    // Python 3 from the person's machine: the py launcher's 64-bit first
    // (a 32-bit Python runs out of memory on a Vista/7 install.wim), then
    // any py -3, then python, then python3. None found is said plainly.
    let mut last = String::new();
    for (program, prefix) in [
        ("py", vec!["-3-64"]),
        ("py", vec!["-3"]),
        ("python", vec![]),
        ("python3", vec![]),
    ] {
        let out = std::process::Command::new(program)
            .args(&prefix)
            .arg("-u")
            .arg(&script)
            .args(["--era", era.dir(), "--iso", iso, "--out"])
            .arg(&root)
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(std::process::Stdio::null())
            .output();
        match out {
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let stderr = String::from_utf8_lossy(&out.stderr);
                let record = format!(
                    "era: {}\niso: {iso}\ninterpreter: {program} {}\nstatus: {}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}\n",
                    era.dir(),
                    prefix.join(" "),
                    out.status
                );
                let _ = std::fs::write(&log_path, &record);
                if out.status.success() {
                    log(&format!("ISO request: {} pack built from the person's ISO", era.dir()));
                    // Remember where this era's ISO lives, so a later
                    // Bevel can re-mount a stale pack by itself instead
                    // of asking again (Athrio, 2026-12-23).
                    let _ = std::fs::write(
                        data_dir().join(format!("iso-path-{}.txt", era.dir())),
                        iso,
                    );
                    return Ok(());
                }
                // The extractor's own clear sentence, when it ran.
                if let Some(line) = stderr
                    .lines()
                    .rev()
                    .map(str::trim)
                    .find(|l| l.starts_with("ERROR:"))
                {
                    let words = line.trim_start_matches("ERROR:").trim().to_string();
                    log(&format!("ISO request: {} pack failed: {words}", era.dir()));
                    return Err(words);
                }
                // No ERROR sentence: the interpreter itself refused (the
                // py launcher with no such Python, a Store stub...). Try
                // the next interpreter before giving up.
                let tail = stderr
                    .lines()
                    .rev()
                    .map(str::trim)
                    .find(|l| !l.is_empty())
                    .unwrap_or("")
                    .to_string();
                last = if tail.is_empty() {
                    format!("{program} {} exited with {} and said nothing", prefix.join(" "), out.status)
                } else {
                    format!("{program} {}: {tail}", prefix.join(" "))
                };
            }
            Err(e) => last = format!("{program}: {e}"),
        }
    }
    let _ = &log_path;
    Err(format!(
        "Python 3 could not run the extractor ({last}); install the 64-bit Python 3 from python.org, then pick the ISO again"
    ))
}

/// Build results arrived (the bar's thread): the window shows them,
/// the pack caches forget what they read, and when every chosen era
/// stands the answer is remembered.
/// Returns the eras whose pack was built: the bar then repaints, tells
/// its programs and (Vista/7) turns Aero on, so the active era
/// reflects its ISO at once, no restart.
pub fn poll() -> Vec<PackEra> {
    let results: Vec<_> = RESULTS.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect();
    if results.is_empty() {
        return Vec::new();
    }
    let built: Vec<PackEra> = results.iter().filter(|(_, r)| r.is_ok()).map(|(era, _)| *era).collect();
    crate::era_assets::forget();
    bevel_winkit::era_pack::forget();
    let settled_active = kit::with::<IsoHost, _>(|h| {
        for (era, outcome) in results {
            h.form.request.built(era, outcome);
        }
        // As soon as the builds settle, the active era (the last ISO
        // picked) takes over -- even before Continue is clicked.
        (!h.form.request.building_any())
            .then(|| h.form.request.active_era())
            .flatten()
            .filter(|era| h.form.request.included_ready().contains(era))
    })
    .flatten();
    // `with` does not repaint: show the built/failed states.
    kit::update::<IsoHost>(|_| {});
    if let Some(era) = settled_active {
        log(&format!("ISO request: {} pack built and active; applying it now", era.dir()));
        ask_apply(Apply::Era(era));
    }
    // Nothing left chosen or building: the primary button now reads
    // Continue (faithful where packs stand, reduced where they do
    // not) and the person closes it themselves.
    if !built.is_empty() {
        crate::properties_window::iso_packs_changed();
    }
    built
}

/// The answer remembered and the window closed: the request does not
/// stand again at the next start. Eras without a pack run reduced,
/// named in the log and in the window's own words.
fn finish() {
    let _ = std::fs::create_dir_all(data_dir());
    if let Err(e) = std::fs::write(
        data_dir().join("iso-setup-done"),
        "answered; delete this file to be asked for your Windows ISOs again\n",
    ) {
        log(&format!("ISO request: the answer could not be remembered ({e}); it will ask again"));
    }
    crate::era_assets::forget();
    bevel_winkit::era_pack::forget();
    kit::close::<IsoHost>();
    let off = switched_off_eras();
    let ready: Vec<&str> = ready_eras()
        .iter()
        .filter(|e| !off.contains(e))
        .map(|e| e.dir())
        .collect();
    log(&format!(
        "ISO request: answered; faithful eras: {}",
        if ready.is_empty() { "none yet (reduced mode)".to_string() } else { ready.join(", ") }
    ));
}
