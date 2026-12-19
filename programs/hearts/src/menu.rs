//! Hearts' menu bar and window menu through the shared Windows menu tracker.

use super::{Game, run};
use bevel_core::hearts::menu::{self, MENUS};
use bevel_core::hearts::table::{HeartsWindow, Part};
use bevel_winkit::menu as native;

pub(super) fn bar(first: usize) {
    let menu = native::MenuBar {
        count: MENUS.len(),
        title_rect: HeartsWindow::title_rect,
        menu: |form, title| (form.era, form.menu(title)),
        show_menu: |form, title| form.show_menu(title),
        back_to_bar: |form, title| form.back_to_bar(title),
        reached_by_keyboard: HeartsWindow::reached_by_keyboard,
        selection: None,
    };
    let vista7 = bevel_winkit::kit::with::<Game, _>(|g| g.form.vista7).unwrap_or(false);
    if let Some(choice) = native::track_bar::<Game>(first, menu)
        && let Some(command) = menu::command_at(choice.title, choice.row, vista7)
    {
        run(command, choice.keyboard);
    }
}

pub(super) fn system(at_pointer: bool, keyboard: bool) {
    native::track_window::<Game>(Part::Icon, |form| form.era, at_pointer, keyboard);
}
