//! Display Properties, what Properties on the classic desktop's menu opens (unless Bevel95
//! Settings' Desktop page says Windows' own display settings): `bevel_core::display::form` draws
//! each look's Background page, `bevel_core::display::pattern` 98's and 2000's Pattern window; this
//! module opens them, keeps each look's choice and carries out OK and Apply.
//!
//! Each look's choice is kept in background.txt in the data folder (`display::parse`,
//! `display::with_choice`): read when the bar starts, and again for every change, which changes
//! only that look's lines (`state_file::change`: never written while it cannot be read). A person
//! who never opens the window has no such file and the plain desktop. Apply puts the choice into
//! effect at once: the classic desktop draws it (`bar::sync_desktop`).

use std::path::PathBuf;
use std::sync::Mutex;

use bevel_core::display::form::{DisplayProperties, DisplayWindow, Page, Part};
use bevel_core::display::items::{self, DesktopItems};
use bevel_core::display::pattern::{self, PatternWindow};
use bevel_core::display::saver::{self, RegAction, RegistryState, SaverChoice, SaverSettings};
use bevel_core::display::{self, Choice, PictureId};
use bevel_core::screensaver::{SaverEra, SaverId};

use crate::{picture_file, pictures, wallpaper_browse};
use bevel_core::theme::Era;
use bevel_winkit::state_file;

use crate::bar::{self, with_app};
use crate::kit::{self, Hosted};
use crate::log::{data_dir, log, path_kind};
use crate::util::take_focus;

/// The live tests' picture (test message 6): a file of the test's own making in the data folder.
const TEST_PICTURE: &str = "bevel95-test-picture.png";

/// Each look's choice in effect (95, 98, 2000), as read from background.txt.
static CHOICES: Mutex<Option<[Choice; 3]>> = Mutex::new(None);
/// Which looks the person has actually chosen for (background.txt
/// carries their lines, or they applied a choice this run): a look
/// never chosen takes its classic wallpaper from the era pack at the
/// start; a chosen (None) stays plain (Athrio, 2026-12-21).
static CHOSEN: Mutex<[bool; 3]> = Mutex::new([false; 3]);
/// The XP style's choice in effect (background.txt's "xp" lines; XP's own Bliss stretched without
/// them).
static XP_CHOICE: Mutex<Option<Choice>> = Mutex::new(None);
/// A live test's choice, shown on the desktop instead of the look's own and never saved
/// (`test_message`): the person's own choice and files stay as they are.
static TEST: Mutex<Option<(Era, Choice)>> = Mutex::new(None);

fn file() -> PathBuf {
    data_dir().join(display::FILE)
}

fn index(era: Era) -> usize {
    match era {
        Era::Win95 => 0,
        Era::Win98 => 1,
        Era::Win2000 => 2,
    }
}

/// Reads background.txt (the bar's start). Missing: every look plain. Unreadable: logged by
/// `load`, every look plain, the file kept as it is and not written over.
pub fn load() {
    let text = state_file::load(&file()).text();
    let choices = match &text {
        Some(text) => display::parse(text),
        None => Default::default(),
    };
    let xp = text.as_deref().map_or_else(display::xp_default, display::parse_xp);
    if let Ok(mut c) = XP_CHOICE.lock() {
        *c = Some(xp);
    }
    if let Ok(mut c) = CHOSEN.lock() {
        *c = Era::ALL.map(|era| text.as_deref().is_some_and(|t| display::chosen_in(t, era)));
    }
    let chosen = choices.iter().filter(|c| **c != Choice::plain()).count();
    if chosen > 0 {
        log(&format!("background.txt: a wallpaper or pattern chosen for {chosen} of the looks"));
    }
    if let Ok(mut c) = CHOICES.lock() {
        *c = Some(choices);
    }
}

/// What the classic desktop shows in `era`: a live test's choice while there is one, else the
/// look's own.
pub fn choice(era: Era) -> Choice {
    if let Some((e, c)) = TEST.lock().ok().and_then(|t| t.clone())
        && e == era
    {
        return c;
    }
    saved(era)
}

/// The look's choice in effect (without a live test's).
fn saved(era: Era) -> Choice {
    CHOICES.lock().ok().and_then(|c| c.as_ref().map(|all| all[index(era)].clone())).unwrap_or_default()
}

/// Whether the person has chosen a background for `era` themselves.
pub fn chosen(era: Era) -> bool {
    CHOSEN.lock().map(|c| c[index(era)]).unwrap_or(false)
}

/// What the XP desktop shows: the XP style's choice in effect.
pub fn xp_choice() -> Choice {
    XP_CHOICE.lock().ok().and_then(|c| c.clone()).unwrap_or_else(display::xp_default)
}

/// Whether the bar draws in the XP style (its Display Properties and desktop are XP's).
fn xp_style() -> bool {
    with_app(|app| app.bar_style == bevel_core::theme::BarStyle::Xp).unwrap_or(false)
}

/// OK and Apply under the XP style: `choice` is now XP's; saved (only the "xp" lines change) and
/// shown on the XP desktop.
fn put_in_effect_xp(choice: Choice) {
    if let Ok(mut c) = XP_CHOICE.lock() {
        *c = Some(choice.clone());
    }
    if let Some(id) = choice.to_read(Era::Win2000) {
        pictures::again(&id, pictures::Anew::IfFailed);
    }
    let path = file();
    if let Err(e) = state_file::change(&path, "", |text| display::with_xp_choice(text, &choice))
        && !state_file::is_read_only(&e)
    {
        log(&format!("could not save the XP wallpaper to {}: {e}", path_kind(&path)));
    }
    log(&format!("display: XP wallpaper {}, {}", choice.wallpaper_said(), choice.show.word()));
    bar::sync_desktop();
}

/// OK and Apply: `choice` is now `era`'s; saved (only that look's lines change) and shown.
fn put_in_effect(era: Era, choice: Choice) {
    if let Ok(mut c) = CHOICES.lock() {
        c.get_or_insert_with(Default::default)[index(era)] = choice.clone();
    }
    if let Ok(mut c) = CHOSEN.lock() {
        c[index(era)] = true;
    }
    // A live test's choice never hides what the person chose.
    drop_test();
    // The picture chosen is read anew if it could not be read before (the drive is there now).
    if let Some(id) = choice.to_read(era) {
        pictures::again(&id, pictures::Anew::IfFailed);
    }
    let path = file();
    if let Err(e) = state_file::change(&path, "", |text| display::with_choice(text, era, &choice))
        && !state_file::is_read_only(&e)
    {
        // The choice holds for this run (the desktop shows it); the file stays as it was.
        log(&format!("could not save the wallpaper and pattern to {}: {e}", path_kind(&path)));
    }
    // Windows' own names, Bevel95's data: no text from outside Bevel95 (a person's own picture
    // never by its file's name or path).
    log(&format!(
        "display: {} wallpaper {}, {}, pattern {}",
        era.title(),
        choice.wallpaper_said(),
        choice.show.word(),
        choice.pattern.as_deref().unwrap_or("(None)")
    ));
    bar::sync_desktop();
}

/// The picture the classic desktop draws, when it shows (the same test as `bar::sync_desktop`:
/// switched on, and the bar is Bevel95's): the look's choice in effect, or a live test's.
fn desktop_id() -> Option<PictureId> {
    if !bar::classic_desktop_shows() {
        return None;
    }
    if xp_style() {
        return xp_choice().to_read(Era::Win2000);
    }
    let era = with_app(|app| app.era)?;
    choice(era).to_read(era)
}

/// The pictures Display Properties' page needs: its monitor's and a Browse... answer's.
///
/// While the window handles a message its state is lifted out of the kit (`kit::with` gives None
/// then, and says nothing), so its monitor's picture is missing from an ask made from inside its
/// own message handling: such an ask passes it in as `extra` (as `input_changed` does), or the
/// monitor's reading would be dropped.
fn page_ids() -> Vec<PictureId> {
    let mut ids = Vec::new();
    if let Some(Some(id)) = kit::with::<DisplayHost, _>(|h| h.form.props.to_read()) {
        ids.push(id);
    }
    ids.extend(browsed_id());
    ids.extend(previous_id());
    ids
}

/// The picture the page's monitor showed just before the one it shows now (the last one only):
/// kept, so going back and forth between two rows of the list reads neither again (the review
/// before 0.1.4, B1). Forgotten when Display Properties closes.
static PREVIOUS: Mutex<Option<PictureId>> = Mutex::new(None);

fn previous_id() -> Option<PictureId> {
    PREVIOUS.lock().ok().and_then(|p| p.clone())
}

/// Every picture to read that is wanted now: the desktop's (only while it shows), Display
/// Properties' page's (`page_ids`), and `extra` (asked for by a window that is busy).
fn wanted(extra: Option<PictureId>) -> Vec<PictureId> {
    let mut ids: Vec<PictureId> = desktop_id().into_iter().collect();
    ids.extend(page_ids());
    ids.extend(extra);
    ids
}

/// The classic desktop went (switched off, or the bar switched to Windows' taskbar): its picture
/// is let go, unless Display Properties' page shows it.
pub fn desktop_gone() {
    pictures::keep_only(&wanted(None));
}

/// The desktop has been handed what came (`bar::sync_desktop`), or Display Properties closed: a
/// large picture is let go, unless the page still shows it (its Apply or OK would need it).
pub fn settle() {
    pictures::let_go_large(&page_ids());
}

/// The desktop must draw its picture again (a new size, look, colors or screens) and the picture
/// of reading `reading` was let go (`pictures::WM_PICTURE_AGAIN`): read again, once.
pub fn desktop_needs_again(reading: u64) {
    if let Some(id) = desktop_id() {
        pictures::again(&id, pictures::Anew::IfLetGoIn(reading));
    }
}

/// Lets go of the pictures no longer wanted and asks for the wanted ones (each read on a thread
/// of its own unless it is there already).
fn ask(extra: Option<PictureId>) {
    let ids = wanted(extra);
    pictures::keep_only(&ids);
    for id in &ids {
        pictures::want(id);
    }
}

/// The picture the desktop draws `choice` with in `era`, when it is one to read and has been read
/// (held, or let go once the desktop made its picture: `pictures::Got`); asked for if not
/// (`bar::sync_desktop`, only while the desktop shows).
pub fn picture_for(era: Era, choice: &Choice) -> Option<pictures::Got> {
    let id = choice.to_read(era)?;
    ask(None);
    pictures::got(&id)
}

/// The person's own picture chosen with Browse... while it is being read (its file's full path).
static BROWSED: Mutex<Option<String>> = Mutex::new(None);

fn browsed_id() -> Option<PictureId> {
    BROWSED.lock().ok().and_then(|b| b.clone()).map(PictureId::Own)
}

/// Browse...: Windows' own file window over Display Properties, which waits behind it
/// (`wallpaper_browse`: its own thread).
fn browse() {
    if wallpaper_browse::is_open() {
        return;
    }
    let Some(hwnd) = kit::hwnd::<DisplayHost>() else { return };
    let Some(era) = kit::with::<DisplayHost, _>(|h| h.form.props.era) else { return };
    // SAFETY: our own window; enabled again when the answer comes or it closes.
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(hwnd, 0) };
    if wallpaper_browse::open(era, hwnd).is_some() {
        log("Browse: Windows' file window opened");
    } else {
        // SAFETY: as above.
        unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(hwnd, 1) };
    }
}

/// The file window has gone (`wallpaper_browse::WM_BROWSED`): Display Properties is usable again;
/// a file chosen is read on its own thread and comes into the list once it can be shown.
pub fn browsed(ticket: u64) {
    let Some(answer) = wallpaper_browse::answer(ticket) else { return };
    if let Some(hwnd) = kit::hwnd::<DisplayHost>() {
        // SAFETY: our own window.
        unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(hwnd, 1) };
        take_focus(hwnd);
    }
    let Some(path) = answer else { return };
    choose_browsed(path);
}

/// A file chosen with Browse...: read on its own thread, always anew (it may have changed on the
/// disk, or have been on a drive that was not there before), then into the list once it can be
/// shown.
fn choose_browsed(path: String) {
    if !display::is_own(&path) {
        cannot_be_shown(picture_file::Refused::Unreadable);
        return;
    }
    let id = PictureId::Own(path.clone());
    if let Ok(mut b) = BROWSED.lock() {
        *b = Some(path);
    }
    pictures::again(&id, pictures::Anew::Always);
    ask(None);
    take_browsed();
}

/// The picture chosen with Browse..., once read: into the list and onto the monitor; or, if it
/// cannot be shown, the look's message and the choice unchanged.
fn take_browsed() {
    let Some(id) = browsed_id() else { return };
    let PictureId::Own(path) = id.clone() else { return };
    match pictures::state(&id) {
        pictures::State::Ready(_, p) => {
            if let Ok(mut b) = BROWSED.lock() {
                *b = None;
            }
            kit::update::<DisplayHost>(|h| {
                h.form.props.add_own(&path);
                h.form.props.set_read(id, Some(p));
            });
        }
        pictures::State::Failed(why) => {
            if let Ok(mut b) = BROWSED.lock() {
                *b = None;
            }
            cannot_be_shown(why);
        }
        _ => {}
    }
}

/// The look's message for a picture chosen that cannot be shown (PROVISIONAL words: nothing
/// measured).
fn cannot_be_shown(why: picture_file::Refused) {
    let text = match why {
        picture_file::Refused::TooLarge => "This picture is too large to be used as wallpaper.",
        picture_file::Refused::Unreadable => "This file cannot be shown as wallpaper. It may be damaged, or it is not a picture Bevel95 can read.",
    };
    crate::confirm_window::message("Display Properties", text);
}

/// Display Properties' monitor gets the picture it waits for, if it has come.
fn feed_window() {
    let need = kit::with::<DisplayHost, _>(|h| h.form.props.to_read().filter(|id| !h.form.props.has_read(id))).flatten();
    if let Some(id) = need
        && let Some(p) = pictures::ready(&id)
    {
        kit::update::<DisplayHost>(|h| h.form.props.set_read(id, Some(p)));
    }
}

/// A reading has finished (`pictures::WM_PICTURE`): what is no longer wanted goes, the monitor
/// and the desktop take what came.
pub fn pictures_came() {
    ask(None);
    take_browsed();
    feed_window();
    bar::sync_desktop();
}

/// The window, while it is open (one at a time).
pub struct DisplayHost {
    form: DisplayWindow,
}

impl Hosted for DisplayHost {
    type F = DisplayWindow;
    fn form(&self) -> &DisplayWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut DisplayWindow {
        &mut self.form
    }
    fn activate(part: Part) {
        activate(part);
    }
    fn request_close() {
        close();
    }
    /// A JPEG or a person's own picture chosen in the list: asked for on its own thread; the
    /// monitor shows the ground until it has come.
    fn input_changed(&mut self) {
        // The Screen Saver page's preview follows its selection and its page.
        sync_saver_preview(&self.form.props);
        let Some(id) = self.form.props.to_read() else { return };
        if self.form.props.has_read(&id) {
            return;
        }
        // What the monitor showed until now stays kept (the last one only).
        if let Some(shown) = self.form.props.read_id().filter(|shown| **shown != id).cloned()
            && let Ok(mut p) = PREVIOUS.lock()
        {
            *p = Some(shown);
        }
        ask(Some(id.clone()));
        // The desktop's large picture may have been let go: the monitor needs it again.
        pictures::again(&id, pictures::Anew::IfLetGo);
        if let Some(p) = pictures::ready(&id) {
            self.form.props.set_read(id, Some(p));
        }
    }
}

/// The Pattern window (98, 2000), a dialog of Display Properties.
pub struct PatternHost {
    form: PatternWindow,
}

impl Hosted for PatternHost {
    type F = PatternWindow;
    fn form(&self) -> &PatternWindow {
        &self.form
    }
    fn form_mut(&mut self) -> &mut PatternWindow {
        &mut self.form
    }
    fn activate(part: pattern::Part) {
        activate_pattern(part);
    }
}

/// XP's Desktop Items (Customize Desktop... under the XP style), a dialog of Display Properties.
pub struct ItemsHost {
    form: DesktopItems,
}

impl Hosted for ItemsHost {
    type F = DesktopItems;
    fn form(&self) -> &DesktopItems {
        &self.form
    }
    fn form_mut(&mut self) -> &mut DesktopItems {
        &mut self.form
    }
    fn activate(part: items::Part) {
        activate_items(part);
    }
}

/// Opens Desktop Items over Display Properties on the page's choice so far; Display Properties
/// waits until it closes. Where XP put it: 29 right and 74 down of its owner's corner.
fn open_items() {
    let Some(owner) = kit::hwnd::<DisplayHost>() else { return };
    let Some(Some((icons, missing))) = kit::with::<DisplayHost, _>(|h| h.form.props.xp_items()) else { return };
    let Some(form) = with_app(|app| DesktopItems::new(icons, missing, &app.fonts())) else { return };
    let place = |_w: i32, _h: i32| {
        let mut r = windows_sys::Win32::Foundation::RECT::default();
        // SAFETY: our own window; a plain query into a local.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(owner, &mut r) };
        let s = with_app(|app| app.scale).unwrap_or(bevel_core::scale::Scale::ONE);
        (r.left + s.len(29), r.top + s.len(74))
    };
    if kit::open_dialog(owner, ItemsHost { form }, place).is_some() {
        log("opened Desktop Items");
    }
}

/// Desktop Items' OK hands its boxes to Display Properties (whose Apply lights; the desktop changes
/// with Display Properties' Apply or OK, as XP's); Cancel and the X throw them away.
fn activate_items(part: items::Part) {
    match part {
        items::Part::Ok => {
            let chosen = kit::with::<ItemsHost, _>(|h| h.form.chosen());
            kit::close::<ItemsHost>();
            if let Some(chosen) = chosen {
                kit::update::<DisplayHost>(|h| h.form.props.take_xp_items(&chosen));
            }
        }
        items::Part::Cancel | items::Part::TitleClose => kit::close::<ItemsHost>(),
        items::Part::TitleHelp => crate::window_list::launch("https://support.microsoft.com/windows"),
        _ => {}
    }
}

/// Properties on the desktop's menu (or Alt+Enter on it): Display Properties, or Windows' own
/// display settings when Bevel95 Settings says so (`windows_display_settings`).
pub fn open_from_desktop() {

    if with_app(|app| app.windows_display_settings).unwrap_or(false) {
        log("desktop: Properties opens Windows' display settings (Bevel95 Settings says so)");
        crate::window_list::launch(bar::WINDOWS_DISPLAY_SETTINGS);
        return;
    }
    open();
}

/// Opens Display Properties on the look's choice in effect (or brings it forward).
pub fn open() {
    // While the welcome is open it alone decides the settings (W4): it comes forward instead.
    if crate::welcome_window::in_the_way() {
        return;
    }
    if let Some(hwnd) = kit::hwnd::<PatternHost>().or_else(kit::hwnd::<ItemsHost>).or_else(kit::hwnd::<DisplayHost>) {
        take_focus(hwnd);
        return;
    }
    let Some(era) = with_app(|app| app.era) else { return };
    let xp = xp_style();
    // Under the XP style XP's own Display Properties: the Desktop tab (`DisplayProperties::new_xp`).
    let applied = if xp { xp_choice() } else { saved(era) };
    let mut props = if xp { DisplayProperties::new_xp(applied.clone()) } else { DisplayProperties::new(era, applied.clone()) };
    let era = if xp { Era::Win2000 } else { era };
    // The Effects page (98, 2000: Bevel95's own desktop icons, GitHub issue 18), while Bevel95's
    // desktop is there; an icon whose program file is missing is not listed.
    if xp {
        if let Some(now) = crate::desktop::own_icons() {
            props.set_xp_icons(now);
        }
    } else if let Some(now) = crate::desktop::own_icons() {
        props.set_icons(now.into_iter().filter(|&(_, _, available)| available).map(|(system, shown, _)| (system, shown)).collect());
    }
    // The Settings tab (2026-12-12): the colour modes, under the classic style only (the looks
    // that have them: 95, 98, 2000), showing the mode in effect and the main screen's size.
    if let Some((colors, size)) =
        with_app(|app| (app.bar_style == bevel_core::theme::BarStyle::Classic).then_some((app.colors, (app.monitor.right - app.monitor.left, app.monitor.bottom - app.monitor.top)))).flatten()
    {
        props.set_colors(colors);
        props.screen_size = size;
    }
    // The Screen Saver page (2026-12-16): the look's savers, the choice in effect
    // from screensaver.txt, registration off unless it was opted into there.
    let saver_era = with_app(|app| SaverEra::from_look(app.era, app.bar_style)).unwrap_or(SaverEra::Win2000);
    props.set_saver_page(saver_era, load_saver_settings().choice());
    let Some(form) = with_app(|app| DisplayWindow::new(props, &app.fonts())) else { return };
    // Near the main screen's top left, as Bevel95's other property windows (Date/Time).
    let place = |w: i32, h: i32| {
        with_app(|app| {
            let s = app.scale;
            let x = (app.monitor.left + s.len(44)).min(app.monitor.right - w).max(app.monitor.left);
            let y = (app.monitor.top + s.len(44)).min(app.bar_top_on_screen() - h).max(app.monitor.top);
            (x, y)
        })
        .unwrap_or((0, 0))
    };
    if kit::open(DisplayHost { form }, place).is_some() {
        log("opened Display Properties");
        // Where the form stands in the window, for the saver preview's child window.
        let geometry = with_app(|app| app.scale).map(|scale| (scale, kit::origin_of::<DisplayHost>()));
        if let Ok(mut kept) = SAVER_GEOMETRY.lock() {
            *kept = geometry;
        }
        sync_saver_preview_now();
        // The look's own picture, for the monitor: read anew if it could not be read before (the
        // drive is there now) or was let go once the desktop had made its picture (a large one).
        if let Some(id) = applied.to_read(era) {
            pictures::again(&id, pictures::Anew::IfNotHeld);
        }
        ask(None);
        feed_window();
    }
}

/// Closes Display Properties and its Pattern window, applying nothing.
pub fn close() {
    stop_saver_preview();
    // An open file window of Browse... goes too; a picture being read for it is dropped.
    wallpaper_browse::close();
    if let Ok(mut b) = BROWSED.lock() {
        *b = None;
    }
    if let Ok(mut p) = PREVIOUS.lock() {
        *p = None;
    }
    kit::close::<PatternHost>();
    kit::close::<ItemsHost>();
    kit::close::<DisplayHost>();
    // Its monitor's picture is let go (unless the desktop draws it; a large one the desktop draws
    // is let go too, the desktop having made its own picture from it).
    ask(None);
    settle();
}

/// The bar's look, colors or size changed: the windows close (they show the old look's lists;
/// what was applied stays applied).
pub fn look_changed() {
    if kit::hwnd::<DisplayHost>().is_some() || kit::hwnd::<PatternHost>().is_some() || kit::hwnd::<ItemsHost>().is_some() {
        close();
    }
    // A live test's choice goes with the look it was made in (it never comes back with it).
    if drop_test() {
        bar::sync_desktop();
    }
}

/// The bar's colour mode changed (the Settings tab's Apply, or the Bevel95 menu's Colors with the
/// window open): Display Properties stays open, drawn in the new colours where it stands, its
/// Settings tab showing the mode in effect (a choice made on the tab and not applied stays only if
/// it is the same). Its Pattern window and Desktop Items close applying nothing, as at a new look.
pub fn colors_changed() {
    kit::close::<PatternHost>();
    kit::close::<ItemsHost>();
    if let Some(hwnd) = kit::hwnd::<DisplayHost>()
        && let Some(now) = with_app(|app| app.colors)
    {
        kit::update::<DisplayHost>(|h| {
            let p = &mut h.form.props;
            (p.colors, p.colors_applied) = (now, now);
        });
        let mut r = windows_sys::Win32::Foundation::RECT::default();
        // SAFETY: our own window; a plain query into a local.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut r) };
        kit::retheme::<DisplayHost>(|_, _| (r.left, r.top));
        log("display: Display Properties follows the new colours");
    }
    if drop_test() {
        bar::sync_desktop();
    }
}

/// Takes a live test's choice away; true if there was one.
fn drop_test() -> bool {
    let gone = TEST.lock().ok().and_then(|mut t| t.take()).is_some();
    if gone {
        log("display: the live test's choice is gone; the look's own shows again");
    }
    gone
}

/// OK and Apply: the Background page's choice (when it changed) and the Effects page's icons
/// changed since the last Apply (handed to the desktop's thread, which keeps them in desktop.txt).
fn apply() {
    let mut applied = None;
    let mut icons = (Vec::new(), Vec::new());
    let mut colors = None;
    let mut saver_applied = None;
    kit::update::<DisplayHost>(|h| {
        if h.form.props.background_changed() {
            applied = Some((h.form.props.xp, h.form.props.era, h.form.props.apply()));
        }
        icons = h.form.props.apply_icons();
        colors = h.form.props.apply_colors();
        saver_applied = h.form.props.apply_saver();
    });
    if let Some((choice, registration_changed)) = saver_applied {
        apply_saver_choice(choice, registration_changed);
    }
    // The Settings tab's colour mode: through the bar's own message, as the Bevel95 menu's Colors
    // (`bar::set_colors`: saved as `colors`, everything drawn anew). Posted, so that the window is
    // not changed under its own button's handling.
    if let Some(depth) = colors {
        log(&format!("display: Settings puts {} into effect", depth.title()));
        bar::post_colors(depth);
    }
    match applied {
        Some((true, _, choice)) => put_in_effect_xp(choice),
        Some((false, era, choice)) => put_in_effect(era, choice),
        None => {}
    }
    let (back, off) = icons;
    if !back.is_empty() || !off.is_empty() {
        log(&format!("display: Effects puts {} icons back and takes {} off the desktop", back.len(), off.len()));
    }
    crate::desktop::change_own_icons(true, back);
    crate::desktop::change_own_icons(false, off);
}

fn activate(part: Part) {
    let Some(enabled) = kit::with::<DisplayHost, _>(|h| h.form.props.enabled(part)) else { return };
    if !enabled {
        return;
    }
    match part {
        Part::Ok => {
            apply();
            close();
        }
        Part::Apply => apply(),
        Part::Cancel | Part::TitleClose => close(),
        Part::TitleHelp => crate::window_list::launch("https://support.microsoft.com/windows"),
        Part::PatternButton => open_pattern(),
        Part::CustomizeDesktop => open_items(),
        Part::Browse => browse(),
        // Settings... and Preview start the saver program beside the bar: /c for the
        // chosen saver's settings, /s for a full-screen preview of it (the monitor's
        // little preview is the /p child window, `sync_saver_preview`).
        Part::SaverSettings => start_saver_program("/c"),
        Part::SaverPreview => start_saver_program("/s"),
        _ => {}
    }
}

/// Opens the Pattern window over Display Properties, on the page's pattern; Display Properties
/// waits until it closes. Where Windows put it: at the top left of its owner's inside.
fn open_pattern() {
    let Some(owner) = kit::hwnd::<DisplayHost>() else { return };
    let Some((era, chosen)) = kit::with::<DisplayHost, _>(|h| (h.form.props.era, h.form.props.shown.pattern.clone())) else {
        return;
    };
    let form = PatternWindow::new(era, chosen.as_deref());
    let place = |_w: i32, _h: i32| {
        let mut r = windows_sys::Win32::Foundation::RECT::default();
        // SAFETY: our own window; a plain query into a local.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(owner, &mut r) };
        let s = with_app(|app| app.scale).unwrap_or(bevel_core::scale::Scale::ONE);
        (r.left + s.len(3), r.top + s.len(22))
    };
    if kit::open_dialog(owner, PatternHost { form }, place).is_some() {
        log("opened the Pattern window");
    }
}

fn activate_pattern(part: pattern::Part) {
    match part {
        pattern::Part::Ok => {
            let chosen = kit::with::<PatternHost, _>(|h| h.form.chosen()).flatten();
            kit::close::<PatternHost>();
            kit::update::<DisplayHost>(|h| h.form.props.set_pattern(chosen));
        }
        pattern::Part::Cancel | pattern::Part::TitleClose => kit::close::<PatternHost>(),
        pattern::Part::TitleHelp => crate::window_list::launch("https://support.microsoft.com/windows"),
        _ => {}
    }
}


// ---- the Screen Saver page's host side ----
//
// The page itself is `bevel_core::display::saver`; here are only the things a host
// must do: start the saver program (`programs/screensaver`, beside the bar in
// `programs\`), keep its `/p` preview child window on the page's monitor, save the
// choice to screensaver.txt, and — only when the person opted in on the page and
// confirmed it — write the three screen-saver values under
// HKCU\Control Panel\Desktop that `saver::plan_registration` decided. No system
// `.scr` file is ever touched; turning the opt-in off restores what was there.

fn saver_file() -> PathBuf {
    data_dir().join(saver::FILE)
}

fn load_saver_settings() -> SaverSettings {
    SaverSettings::parse(&state_file::load(&saver_file()).text().unwrap_or_default())
}

/// Changes screensaver.txt: read again, changed, written whole; a file that cannot
/// be read is never replaced.
fn save_saver_settings(change: impl FnOnce(&mut SaverSettings)) {
    let path = saver_file();
    let result = state_file::change(&path, "", |text| {
        let mut settings = SaverSettings::parse(text);
        change(&mut settings);
        settings.to_text()
    });
    if let Err(e) = result
        && !state_file::is_read_only(&e)
    {
        log(&format!("display: could not save the screen saver choice to {}: {e}", path_kind(&path)));
    }
}

/// The saver program beside the bar (`programs\screensaver.exe` in a copy, flat in a
/// development folder), when it is there.
fn saver_program() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    [dir.join("programs").join("screensaver.exe"), dir.join("screensaver.exe")].into_iter().find(|path| path.is_file())
}

/// Settings... (`/c`) and Preview (`/s`) on the page: the saver program with the
/// saver's slug, so it acts on the one selected before Apply.
fn start_saver_program(switch: &str) {
    let chosen = kit::with::<DisplayHost, _>(|h| h.form.props.saver.as_ref().and_then(|page| page.chosen())).flatten();
    let Some(id) = chosen else { return };
    let Some(program) = saver_program() else {
        log("display: screensaver.exe is not beside the bar; Settings and Preview do nothing");
        crate::confirm_window::message(
            "Display Properties",
            "The screen saver program (screensaver.exe) was not found beside Bevel95, so this cannot be opened.",
        );
        return;
    };
    match std::process::Command::new(&program).args([switch, id.slug()]).spawn() {
        Ok(_) => log(&format!("display: screen saver {switch} for {}", bevel_core::screensaver::info(id).name)),
        Err(e) => log(&format!("display: could not start the screen saver program: {e}")),
    }
}

/// The preview child window and the saver program running in it.
struct SaverPreview {
    container: usize,
    child: std::process::Child,
    saver: SaverId,
}

static SAVER_PREVIEW: Mutex<Option<SaverPreview>> = Mutex::new(None);
/// The window's scale and the form's origin in it, noted when Display Properties
/// opened (the preview's place in screen pixels comes from these).
static SAVER_GEOMETRY: Mutex<Option<(bevel_core::scale::Scale, (i32, i32))>> = Mutex::new(None);

/// Stops the preview: the saver program first, then its container window.
fn stop_saver_preview() {
    let preview = SAVER_PREVIEW.lock().ok().and_then(|mut kept| kept.take());
    if let Some(mut preview) = preview {
        let _ = preview.child.kill();
        let _ = preview.child.wait();
        // SAFETY: our own child window of Display Properties.
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(
                preview.container as windows_sys::Win32::Foundation::HWND,
            )
        };
    }
}

/// The preview as the page now stands, read through the kit (after opening).
fn sync_saver_preview_now() {
    let state = kit::with::<DisplayHost, _>(|h| {
        (h.form.props.current_page(), h.form.props.saver.as_ref().and_then(|page| page.chosen()), h.form.props.saver_preview_rect())
    });
    if let Some((page, chosen, rect)) = state {
        sync_saver_preview_to(page, chosen, rect);
    }
}

/// The preview as the page now stands (from `input_changed`, with the window
/// borrowed: only the child window and the saver program are touched, never the
/// kit's own windows).
fn sync_saver_preview(props: &DisplayProperties) {
    let chosen = props.saver.as_ref().and_then(|page| page.chosen());
    sync_saver_preview_to(props.current_page(), chosen, props.saver_preview_rect());
}

fn sync_saver_preview_to(page: Page, chosen: Option<SaverId>, rect: bevel_core::fb::Rect) {
    let want = (page == Page::ScreenSaver).then_some(chosen).flatten();
    let running = SAVER_PREVIEW.lock().ok().and_then(|kept| kept.as_ref().map(|preview| preview.saver));
    if running == want {
        return;
    }
    stop_saver_preview();
    let Some(id) = want else { return };
    let (Some(owner), Some(program)) = (kit::hwnd::<DisplayHost>(), saver_program()) else {
        if saver_program().is_none() {
            log("display: screensaver.exe is not beside the bar; the Screen Saver page has no preview");
        }
        return;
    };
    let Some((scale, origin)) = SAVER_GEOMETRY.lock().ok().and_then(|kept| *kept) else { return };
    // The monitor's screen in the window's pixels: the form's origin plus the
    // preview rectangle, scaled as the window is scaled.
    let (x, y) = (scale.at(origin.0 + rect.x), scale.at(origin.1 + rect.y));
    let (w, h) = (scale.len(rect.w), scale.len(rect.h));
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WS_CHILD, WS_VISIBLE};
    let class = bevel_winkit::util::wide("STATIC");
    // SAFETY: a system window class; our own window as parent; the container is
    // destroyed in `stop_saver_preview` (or with Display Properties itself).
    let container = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            bevel_winkit::util::wide("").as_ptr(),
            WS_CHILD | WS_VISIBLE,
            x,
            y,
            w,
            h,
            owner,
            std::ptr::null_mut(),
            windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()),
            std::ptr::null(),
        )
    };
    if container.is_null() {
        log("display: the screen saver preview's window could not be made");
        return;
    }
    // `/p <hwnd> <slug>`: the classic preview argument, with our slug extension.
    match std::process::Command::new(&program).args(["/p", &(container as usize).to_string(), id.slug()]).spawn() {
        Ok(child) => {
            if let Ok(mut kept) = SAVER_PREVIEW.lock() {
                *kept = Some(SaverPreview { container: container as usize, child, saver: id });
            }
            log(&format!("display: screen saver preview of {}", bevel_core::screensaver::info(id).name));
        }
        Err(e) => {
            log(&format!("display: could not start the screen saver preview: {e}"));
            // SAFETY: our own child window, just made.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(container) };
        }
    }
}

/// OK and Apply on the Screen Saver page: the choice is saved; the registration
/// part, when it changed, is planned by the core and written here — behind an
/// explicit confirmation when it would replace a screen saver that is not ours.
fn apply_saver_choice(choice: SaverChoice, registration_changed: bool) {
    save_saver_settings(|settings| {
        settings.chosen = choice.chosen;
        settings.wait_minutes = choice.wait_minutes;
    });
    log(&format!(
        "display: screen saver {}, wait {} minutes{}",
        choice.chosen.map_or("(None)", |id| bevel_core::screensaver::info(id).name),
        choice.wait_minutes,
        if choice.registered { ", registered as the Windows screen saver" } else { "" }
    ));
    if !registration_changed {
        return;
    }
    let program = saver_program().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
    let current = read_saver_registry();
    let saved = load_saver_settings().previous;
    let plan = saver::plan_registration(choice.registered, choice.chosen, choice.wait_minutes, &program, &current, saved.as_ref());
    if plan.needs_confirmation && !confirm_registration(choice) {
        // The person said no: the opt-in goes back off on the page and in the file,
        // and the registry was never touched.
        kit::update::<DisplayHost>(|h| {
            if let Some(page) = h.form.props.saver.as_mut() {
                page.shown.registered = false;
                page.applied.registered = false;
            }
        });
        save_saver_settings(|settings| settings.registered = false);
        log("display: registering the screen saver was not confirmed; nothing was changed");
        return;
    }
    match write_saver_registry(&plan.actions) {
        Ok(()) => {
            save_saver_settings(|settings| {
                settings.registered = plan.registered;
                settings.previous = plan.previous.clone();
            });
            log(if plan.registered {
                "display: Bevel Frutivia is now the Windows screen saver (turn it off on the Screen Saver page to undo)"
            } else {
                "display: the previous Windows screen saver was restored"
            });
        }
        Err(e) => {
            log(&format!("display: could not write the screen saver registration: {e}"));
            crate::confirm_window::message(
                "Display Properties",
                "Windows would not let Bevel95 change the screen saver registration. Nothing was changed.",
            );
        }
    }
}

/// The explicit confirmation before registration replaces the current screen saver.
fn confirm_registration(choice: SaverChoice) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONQUESTION, MB_YESNO, MessageBoxW};
    let owner = kit::hwnd::<DisplayHost>().unwrap_or(std::ptr::null_mut());
    let name = choice.chosen.map_or("the chosen saver", |id| bevel_core::screensaver::info(id).name);
    let text = format!(
        "Use {name} as your Windows screen saver?\n\n\
         Windows will start it after {} minutes without input, instead of your current screen saver. \
         Your current screen saver is remembered: turning this off on the Screen Saver page restores it. \
         No system file is replaced.",
        choice.wait_minutes
    );
    // SAFETY: our own window (or none) and terminated strings that live through the call.
    let answer = unsafe {
        MessageBoxW(
            owner,
            bevel_winkit::util::wide(&text).as_ptr(),
            bevel_winkit::util::wide("Display Properties").as_ptr(),
            MB_YESNO | MB_ICONQUESTION,
        )
    };
    answer == IDYES
}

/// The three screen-saver values under HKCU\Control Panel\Desktop, as they stand.
fn read_saver_registry() -> RegistryState {
    use std::ptr::null_mut;
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    let read = |name: &str| -> Option<String> {
        let (key, value) = (bevel_winkit::util::wide("Control Panel\\Desktop"), bevel_winkit::util::wide(name));
        let mut size = 0u32;
        // SAFETY: valid strings; the first call only asks for the size.
        unsafe {
            if RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut size) != 0 {
                return None;
            }
            let mut data = vec![0u8; size as usize];
            if RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                data.as_mut_ptr().cast(),
                &mut size,
            ) != 0
            {
                return None;
            }
            data.truncate(size as usize);
            let units: Vec<u16> = data.as_chunks::<2>().0.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
            Some(String::from_utf16_lossy(&units).trim_end_matches('\0').to_string())
        }
    };
    RegistryState { exe: read("SCRNSAVE.EXE"), active: read("ScreenSaveActive"), timeout: read("ScreenSaveTimeOut") }
}

/// Writes a plan's actions: only SCRNSAVE.EXE, ScreenSaveActive and
/// ScreenSaveTimeOut under HKCU\Control Panel\Desktop, then tells Windows through
/// the documented SystemParametersInfo so the change counts at once.
fn write_saver_registry(actions: &[RegAction]) -> Result<(), String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW,
    };
    if actions.is_empty() {
        return Ok(());
    }
    let key_path = bevel_winkit::util::wide("Control Panel\\Desktop");
    let mut key: HKEY = null_mut();
    // SAFETY: valid strings and an out-pointer; the key is closed below.
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key_path.as_ptr(), 0, KEY_SET_VALUE, &mut key) };
    if status != ERROR_SUCCESS {
        return Err(format!("RegOpenKeyExW error {status}"));
    }
    let mut result = Ok(());
    let mut active: Option<bool> = None;
    let mut timeout: Option<u32> = None;
    for action in actions {
        let (name, value): (&str, Option<String>) = match action {
            RegAction::SetExe(path) => ("SCRNSAVE.EXE", Some(path.clone())),
            RegAction::DeleteExe => ("SCRNSAVE.EXE", None),
            RegAction::SetActive(on) => {
                active = Some(*on);
                ("ScreenSaveActive", Some(if *on { "1".into() } else { "0".into() }))
            }
            RegAction::DeleteActive => ("ScreenSaveActive", None),
            RegAction::SetTimeoutSecs(secs) => {
                timeout = Some(*secs);
                ("ScreenSaveTimeOut", Some(secs.to_string()))
            }
            RegAction::DeleteTimeout => ("ScreenSaveTimeOut", None),
        };
        let name = bevel_winkit::util::wide(name);
        // SAFETY: `key` is open; the data is the terminated string's bytes.
        let status = unsafe {
            match &value {
                Some(text) => {
                    let data = bevel_winkit::util::wide(text);
                    RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32)
                }
                None => RegDeleteValueW(key, name.as_ptr()),
            }
        };
        if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND && result.is_ok() {
            result = Err(format!("registry write error {status}"));
        }
    }
    // SAFETY: opened above.
    unsafe { RegCloseKey(key) };
    result?;
    // The documented way to make it count now, without signing out.
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_SETSCREENSAVEACTIVE, SPI_SETSCREENSAVETIMEOUT, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
    };
    // SAFETY: plain values; no pointers are read for these two actions.
    unsafe {
        if let Some(on) = active {
            SystemParametersInfoW(SPI_SETSCREENSAVEACTIVE, u32::from(on), null_mut(), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
        }
        if let Some(secs) = timeout {
            SystemParametersInfoW(SPI_SETSCREENSAVETIMEOUT, secs, null_mut(), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
        }
    }
    let _ = null::<u8>();
    Ok(())
}

/// `Bevel95.Bar.Display` (live tests, by name from a DPI-aware process): wParam 0 opens Display
/// Properties, 1 closes it (and the Pattern window) applying nothing, 2 opens the Pattern window
/// over it, 3 shows the look's wallpaper number lParam (1 = the list's first) tiled on the desktop,
/// 4 the look's pattern number lParam, 5 takes a test's choice away again. A test's choice is never
/// saved and never changes the person's own: the desktop shows it until 5, a restart, a change of
/// look, colors or size, or the person's Apply or OK. 2 opens the Pattern window only where a
/// person could (98 and 2000, Pattern... not grayed). 6 shows the test picture
/// `bevel95-test-picture.png` of the data folder (a file the test makes and takes away again):
/// lParam 0 tiled, 1 centered, 2 stretched; it is read on its own thread like a person's picture.
pub fn test_message(wparam: usize, lparam: isize) {
    let Some(era) = with_app(|app| app.era) else { return };
    match wparam {
        0 => open(),
        1 => close(),
        // Only where a person could: a look that has the Pattern window, its button not grayed.
        2 if kit::with::<DisplayHost, _>(|h| h.form.props.era != Era::Win95 && h.form.props.enabled(Part::PatternButton)) == Some(true) => {
            open_pattern()
        }
        3 | 4 => {
            let n = usize::try_from(lparam).unwrap_or(0).max(1) - 1;
            let mut c = Choice::plain();
            if wparam == 3 {
                c.wallpaper = display::wallpapers(era).get(n).map(|w| w.name.to_string());
                c.show = display::Show::Tile;
            } else {
                c.pattern = display::patterns(era).get(n).map(|p| p.name.to_string());
            }
            log(&format!("display: a live test shows {} (not saved)", if wparam == 3 { "a wallpaper" } else { "a pattern" }));
            if let Ok(mut t) = TEST.lock() {
                *t = Some((era, c));
            }
            bar::sync_desktop();
        }
        5 if drop_test() => bar::sync_desktop(),
        // The test picture of a live test (a file of the test's own making in the data folder,
        // by its fixed name: never a path of the person's), lParam 0 tiled, 1 centered, 2
        // stretched (95: centered).
        6 => {
            let mut c = Choice::plain();
            c.wallpaper = Some(data_dir().join(TEST_PICTURE).to_string_lossy().into_owned());
            c.show = match lparam {
                1 => display::Show::Center,
                2 if era != Era::Win95 => display::Show::Stretch,
                2 => display::Show::Center,
                _ => display::Show::Tile,
            };
            log(&format!("display: a live test shows its test picture {} (not saved)", c.show.word()));
            if let Ok(mut t) = TEST.lock() {
                *t = Some((era, c));
            }
            bar::sync_desktop();
        }
        // 7 (2026-12-12): the open window shows its Settings tab (where it has one), the colours'
        // list with the keyboard, as a click on the tab does; nothing is chosen.
        7 => kit::update::<DisplayHost>(|h| {
            let p = &mut h.form.props;
            if let Some(i) = p.pages.iter().position(|&pg| pg == bevel_core::display::form::Page::Settings) {
                p.show_page(i);
                p.focus = Part::ColorList;
            }
        }),
        // 8 (2026-12-12): Bevel95 Settings opens on its Theme page (where the colours were), for
        // photographing it; nothing is chosen.
        8 => crate::properties_window::open_settings_on(bevel_core::properties::Page::Theme),
        // 9 (2026-12-12): on the open window's Settings tab, entry lParam of the colours' list (0 16,
        // 1 256, 2 True Color) chosen and Apply carried out, as the person's choice and Apply do (the
        // mode is saved: for a scratch copy only).
        9 => {
            let chosen = kit::with::<DisplayHost, _>(|h| {
                let p = &mut h.form.props;
                p.pages.contains(&bevel_core::display::form::Page::Settings) && {
                    p.choose_color(usize::try_from(lparam).unwrap_or(usize::MAX));
                    true
                }
            });
            if chosen == Some(true) {
                activate(Part::Apply);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevel_core::display::Show;

    #[test]
    fn a_choice_is_saved_for_its_look_only_and_read_back() {
        let _turn = pictures::TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = data_dir();
        assert!(!dir.to_string_lossy().contains("AppData\\Local\\Bevel95"), "a scratch data folder");
        let path = file();
        let _ = std::fs::remove_file(&path);
        load();
        assert_eq!(saved(Era::Win98), Choice::plain(), "no file: the plain desktop");
        let forest = Choice { wallpaper: Some("Forest".into()), show: Show::Tile, pattern: None };
        if let Ok(mut c) = CHOICES.lock() {
            c.get_or_insert_with(Default::default)[1] = forest.clone();
        }
        state_file::change(&path, "", |text| display::with_choice(text, Era::Win98, &forest)).unwrap();
        let tulip = Choice { wallpaper: None, show: Show::Center, pattern: Some("Tulip".into()) };
        state_file::change(&path, "", |text| display::with_choice(text, Era::Win2000, &tulip)).unwrap();
        load();
        assert_eq!((saved(Era::Win95), saved(Era::Win98), saved(Era::Win2000)), (Choice::plain(), forest.clone(), tulip));
        // A live test's choice shows, but is never the look's own.
        *TEST.lock().unwrap() = Some((Era::Win98, Choice { pattern: Some("Bricks".into()), ..Choice::plain() }));
        assert_eq!(choice(Era::Win98).pattern.as_deref(), Some("Bricks"));
        assert_eq!(saved(Era::Win98), forest);
        // The person's Apply or OK takes the test's choice away (the review of 2026-11-21, 7)...
        put_in_effect(Era::Win98, forest.clone());
        assert!(TEST.lock().unwrap().is_none());
        assert_eq!(choice(Era::Win98), forest);
        // ...and so does a change of look.
        *TEST.lock().unwrap() = Some((Era::Win98, Choice { pattern: Some("Bricks".into()), ..Choice::plain() }));
        look_changed();
        assert!(TEST.lock().unwrap().is_none());
        // An unreadable file is kept as it is and every look is plain.
        std::fs::write(&path, [0xFF, 0xFE, 0x41, 0x00]).unwrap();
        load();
        assert_eq!(saved(Era::Win98), Choice::plain());
        assert!(state_file::change(&path, "", |t| display::with_choice(t, Era::Win98, &forest)).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), [0xFF, 0xFE, 0x41, 0x00]);
        let _ = std::fs::remove_file(&path);
    }

    /// A person's own picture that cannot be read at the start (the file gone, the drive not
    /// there): the look stays plain, its line is kept as it is (tried again at the next start),
    /// and Display Properties shows it in the list as the choice.
    #[test]
    fn a_missing_picture_at_the_start_keeps_its_line() {
        let _turn = pictures::TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let path = file();
        let gone = "Z:\\No such drive\\Фото #1=2.v2.jpg";
        let text = format!("# mine\nwin2000 wallpaper = {gone}\nwin2000 display = stretch\nwin2000 pattern = (None)\n");
        std::fs::write(&path, &text).unwrap();
        load();
        let c = saved(Era::Win2000);
        assert_eq!(c.wallpaper.as_deref(), Some(gone));
        let id = c.to_read(Era::Win2000).unwrap();
        pictures::want(&id);
        for _ in 0..500 {
            if !matches!(pictures::state(&id), pictures::State::Reading(..)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(matches!(pictures::state(&id), pictures::State::Failed(_)));
        // The desktop: plain (no picture, no pattern).
        let theme = bevel_core::theme::theme_in(Era::Win2000, bevel_core::theme::Depth::TrueColor);
        assert!(display::background_on(theme, &c, pictures::ready(&id).as_deref(), &[], 64, 48).is_none());
        // The file is as it was; Display Properties lists the picture by its name, chosen.
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        let p = DisplayProperties::new(Era::Win2000, c.clone());
        assert_eq!(p.shown.wallpaper.as_deref(), Some(gone));
        assert!(!p.changed());
        pictures::keep_only(&[]);
        let _ = std::fs::remove_file(&path);
    }
}
