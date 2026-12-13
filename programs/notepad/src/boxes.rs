//! Notepad's small windows: the Find window (98's common Find dialog as a kit form, it stays open
//! beside Notepad) and the shell's About box, as the other programs have it.

use bevel_core::calculator::dialogs::{About, Part as AboutPart};
use bevel_core::notepad::find::{FindDialog, Part, Search};
use bevel_core::notepad::goto::{GoToDialog, Part as GoPart};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::log::log;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetForegroundWindow};

use crate::Notepad;

pub struct Finding {
    form: FindDialog,
}

impl Hosted for Finding {
    type F = FindDialog;
    fn form(&self) -> &FindDialog {
        &self.form
    }
    fn form_mut(&mut self) -> &mut FindDialog {
        &mut self.form
    }
    fn request_close() {
        kit::close::<Finding>();
    }
    fn activate(part: Part) {
        match part {
            Part::FindNext => {
                if let Some(search) = kit::with::<Finding, _>(|f| f.form.search()) {
                    search_for(&search);
                }
            }
            Part::Replace | Part::ReplaceAll => {
                if let Some((search, with)) = kit::with::<Finding, _>(|f| (f.form.search(), f.form.replacement())) {
                    LAST_WITH.with(|w| *w.borrow_mut() = with.clone());
                    replace(&search, &with, part == Part::ReplaceAll);
                }
            }
            Part::Cancel | Part::Close => kit::close::<Finding>(),
            _ => {}
        }
    }
}

thread_local! {
    /// The Replace window's last "Replace with" (it opens with it again, as Windows' did).
    static LAST_WITH: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// The Replace window's Replace (the selection, then the next place) or Replace All; nothing (more)
/// found: "Cannot find".
fn replace(search: &Search, with: &str, all: bool) {
    // Not while a file is read or saved: the text being saved must stay the text saved (an outside
    // review of 2026-12-12, finding 11).
    if crate::files::busy() {
        log("Notepad: Replace while a file is read or saved did nothing");
        return;
    }
    let found = kit::with::<Notepad, _>(|p| if all { p.form.replace_all(search, with) > 0 } else { p.form.replace_next(search, with) }).unwrap_or(false);
    kit::update::<Notepad>(|_| {});
    if !found && !all {
        crate::files::message(&bevel_core::notepad::cannot_find(&search.what));
    }
}

/// Looks for `search` in Notepad's text; not found: 98's "Cannot find" message.
fn search_for(search: &Search) {
    let found = kit::with::<Notepad, _>(|p| p.form.find_next(search)).unwrap_or(false);
    kit::update::<Notepad>(|_| {});
    if !found {
        crate::files::message(&bevel_core::notepad::cannot_find(&search.what));
    }
}

fn near_notepad(w: i32, h: i32) -> (i32, i32) {
    let mut r = RECT::default();
    if let Some(hwnd) = kit::hwnd::<Notepad>() {
        // SAFETY: our own window and a local rectangle.
        unsafe { GetWindowRect(hwnd, &mut r) };
    }
    let scale = kit::look_of::<Notepad>().map(|l| l.scale).unwrap_or_default();
    crate::on_screen((r.left + scale.at(50), r.top + scale.at(162)), w, h)
}

/// Search > Find... (Edit > Find... in 2000 and XP): the Find window; `replace`: Edit > Replace...,
/// the Replace window (an open one of the other kind is closed first; one of the same brought forward).
pub fn find(replace: bool) {
    if kit::with::<Finding, _>(|f| f.form.replace).is_some_and(|open| open != replace) {
        kit::close::<Finding>();
    }
    if let Some(&hwnd) = kit::windows::<Finding>().first() {
        // SAFETY: our own window.
        unsafe { SetForegroundWindow(hwnd) };
        return;
    }
    let (Some(owner), Some(look)) = (kit::hwnd::<Notepad>(), kit::look_of::<Notepad>()) else { return };
    let with = LAST_WITH.with(|w| w.borrow().clone());
    let Some(form) = kit::with::<Notepad, _>(|p| if replace { FindDialog::new_replace(p.form.era, &p.form.last_search, &with) } else { FindDialog::new(p.form.era, &p.form.last_search) }) else { return };
    if kit::open_as(Kind::Owned { owner }, Finding { form }, look, near_notepad).is_none() {
        log("Notepad: the Find window could not be shown");
    }
}

/// Search > Find Next (F3): the last search again; with none yet, the Find window (98's).
pub fn find_next() {
    let Some(last) = kit::with::<Notepad, _>(|p| p.form.last_search.clone()) else { return };
    if last.what.is_empty() {
        return find(false);
    }
    search_for(&last);
}

pub struct GoingTo {
    form: GoToDialog,
}

impl Hosted for GoingTo {
    type F = GoToDialog;
    fn form(&self) -> &GoToDialog {
        &self.form
    }
    fn form_mut(&mut self) -> &mut GoToDialog {
        &mut self.form
    }
    fn request_close() {
        kit::close::<GoingTo>();
    }
    fn activate(part: GoPart) {
        match part {
            GoPart::Ok => {
                let line = kit::with::<GoingTo, _>(|g| g.form.line()).flatten();
                let gone = line.is_some_and(|n| kit::with::<Notepad, _>(|p| p.form.go_to_line(n)).unwrap_or(false));
                if gone {
                    kit::close::<GoingTo>();
                    kit::update::<Notepad>(|_| {});
                } else {
                    // XP's string 31.
                    crate::files::message("Line number out of range");
                }
            }
            GoPart::Cancel | GoPart::Close => kit::close::<GoingTo>(),
            _ => {}
        }
    }
}

/// Edit > Go To... (2000's and XP's "Goto line"), at the window's client corner as 2000's opened.
pub fn go_to() {
    let (Some(owner), Some(look)) = (kit::hwnd::<Notepad>(), kit::look_of::<Notepad>()) else { return };
    let Some(form) = kit::with::<Notepad, _>(|p| GoToDialog::new(p.form.era, p.form.edition == bevel_core::notepad::Edition::WinXp, p.form.caret().line + 1)) else { return };
    let at = |w: i32, h: i32| {
        let mut r = RECT::default();
        if let Some(hwnd) = kit::hwnd::<Notepad>() {
            // SAFETY: our own window and a local rectangle.
            unsafe { GetWindowRect(hwnd, &mut r) };
        }
        let scale = kit::look_of::<Notepad>().map(|l| l.scale).unwrap_or_default();
        crate::on_screen((r.left + scale.at(6), r.top + scale.at(43)), w, h)
    };
    if kit::open_as(Kind::Dialog { owner }, GoingTo { form }, look, at).is_none() {
        log("Notepad: Go To could not be shown");
    }
}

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

/// Help > About Notepad: the shell's About box, as the other programs'.
pub fn about() {
    let (Some(owner), Some(look), Some(era)) = (kit::hwnd::<Notepad>(), kit::look_of::<Notepad>(), kit::with::<Notepad, _>(|p| p.form.era)) else { return };
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: the structure's size is set and the buffer is writable.
    let kib = (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullTotalPhys / 1024);
    let form = About::for_program(era, kib, "Notepad", "About Notepad", bevel_core::notepad::icon_in(era, 32));
    if kit::open_as(Kind::Dialog { owner }, AboutBox { form }, look, near_notepad).is_none() {
        log("Notepad: About could not be shown");
    }
}
