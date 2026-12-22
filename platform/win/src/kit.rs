//! The bar's windows on the control kit: the shared window host (`bevel_winkit::kit`) with what
//! the bar paints with. Each window's state lives in the host's list, not in the bar's `App`;
//! the look, the fonts and the size are copied from the bar when a window opens (`retheme`
//! after a look change), so painting never waits for the bar.

pub use bevel_winkit::kit::*;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos};

use crate::bar::with_app;

/// What the bar paints with now.
fn bar_look() -> Option<Look> {
    with_app(|app| {
        let fonts = app.fonts();
        Look {
            theme: bevel_core::theme::windows_theme(app.theme),
            regular: fonts.regular.clone(),
            bold: fonts.bold.clone(),
            scale: app.scale,
            aero: bevel_winkit::kit::AeroLook::of(app.theme.bar_style, app.seven_color.opaque()).map(|mut a| {
                a.settings = app.glass;
                a.settings.enabled = app.glass.enabled && app.seven_aero && app.seven_transparency;
                a.settings.color = app.seven_color;
                a
            }),
        }
    })
}

/// What the property sheets paint with: the bar's look; under the 7 style's Aero look Windows 7's
/// dialog colours and controls (`WIN7_DIALOGS`; the sheets put Windows 7's frame round
/// themselves). Windows 7 Basic keeps the sheets as they were before Aero came (the bar's look);
/// Aero is on as the bar has it (`bar::aero_now`: at 100% only).
fn sheet_look() -> Option<Look> {
    // Vista/7 sheets always carry the era's dialog look (2026-12-19):
    // Basic kept them in the 2000 dress, which read as not the era.
    let look = bar_look()?;
    if matches!(look.theme.bar_style, bevel_core::theme::BarStyle::Seven | bevel_core::theme::BarStyle::Vista) {
        Some(seven_dialog_look(look))
    } else {
        Some(look)
    }
}

/// The bar's look with Windows 7's dialog colours, controls and letters.
fn seven_dialog_look(look: Look) -> Look {
    let (regular, bold) = (bevel_core::text::tahoma_cleartype(false).clone(), bevel_core::text::tahoma_cleartype(true).clone());
    Look { theme: &bevel_core::theme::WIN7_DIALOGS, regular, bold, ..look }
}

/// `open` for a property sheet (`sheet_look`).
pub fn open_sheet<H: Hosted>(hosted: H, place: impl FnOnce(i32, i32) -> (i32, i32)) -> Option<HWND> {
    open_as(Kind::Tool, hosted, sheet_look()?, place)
}

/// `open` for a window that exists only under the 7 style (Connect to a Network): Windows 7's
/// dialog look under Aero and Basic alike (its frame says which).
pub fn open_seven_window<H: Hosted>(hosted: H, place: impl FnOnce(i32, i32) -> (i32, i32)) -> Option<HWND> {
    open_as(Kind::Tool, hosted, seven_dialog_look(bar_look()?), place)
}

/// `retheme` for a property sheet (`sheet_look`).
pub fn retheme_sheet<H: Hosted>(place: impl FnOnce(i32, i32) -> (i32, i32)) {
    if let Some(look) = sheet_look() {
        retheme_with::<H>(look, |w, h, _| place(w, h));
    }
}

/// Opens a window of kind `H` with what the bar paints with; `place` gets its size in screen
/// pixels and says where it goes. An open one of the same kind is closed first.
pub fn open<H: Hosted>(hosted: H, place: impl FnOnce(i32, i32) -> (i32, i32)) -> Option<HWND> {
    open_as(Kind::Tool, hosted, bar_look()?, place)
}

/// Opens a window of kind `H` as a program's main window with what the bar paints with: a task
/// button with `small` as its picture, not above every window (2000's Add/Remove Programs).
pub fn open_program<H: Hosted>(hosted: H, small: bevel_core::fb::Icon, place: impl FnOnce(i32, i32) -> (i32, i32)) -> Option<HWND> {
    open_as(Kind::Program { small: Some(small), big: None }, hosted, bar_look()?, place)
}

/// Opens a window of kind `H` as a resizable program's main window (a task
/// button, Minimize/Maximize/Close in the era caption, drag-resize): the ISO
/// selector, whose caption buttons Athrio asked for on 2026-12-22.
pub fn open_resizable_program<H: Hosted>(hosted: H, place: impl FnOnce(i32, i32) -> (i32, i32)) -> Option<HWND> {
    let kind = Kind::ResizableProgram {
        small: Some(bevel_core::bevel_icon::icon(16)),
        big: Some(bevel_core::bevel_icon::icon(32)),
    };
    open_as(kind, hosted, bar_look()?, place)
}

/// Opens a window of kind `H` as a dialog of `owner`, one of the bar's own windows: it stays
/// above its owner, which cannot be used until the dialog is closed, and like its owner above
/// every other window.
pub fn open_dialog<H: Hosted>(owner: HWND, hosted: H, place: impl FnOnce(i32, i32) -> (i32, i32)) -> Option<HWND> {
    let hwnd = open_as(Kind::Dialog { owner }, hosted, bar_look()?, place)?;
    // SAFETY: our own window, just made; only its place among the windows changes.
    let raised = unsafe { SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    if raised == 0 {
        crate::log::log("a dialog could not be put above every window (SetWindowPos failed)");
    }
    Some(hwnd)
}

/// After the bar's look or size changed: the open window of kind `H` paints with the new fonts
/// and size, laid out again; `place` says where it goes now (given its size in screen pixels).
pub fn retheme<H: Hosted>(place: impl FnOnce(i32, i32) -> (i32, i32)) {
    if let Some(look) = bar_look() {
        retheme_with::<H>(look, |w, h, _| place(w, h));
    }
}
