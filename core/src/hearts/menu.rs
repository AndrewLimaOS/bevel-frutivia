//! Hearts' Game and Help menus: the labels of MSHEARTS.EXE's HEARTSMENU resource (the same in
//! Windows 95 and 98), the keys of its HEARTSACCEL table (F1 Help Topics, F2 New Game, F7 Options,
//! F8 Sound, F9 Score). New Game is grayed while a game is being played, as on the Reference PC
//! (it deals a new game only once one is over); Sound carries a check mark while the sounds are on.
//! The menu bar itself is Solitaire's (the same two titles, the same Windows 95/98 behaviour).

use crate::card_games::{Background, DeckStyle};
use crate::fb::Rect;
use crate::kit::{Key, Mods};
use crate::paint::{Mark, Menu, MenuEntry};
use crate::text::Fonts;
use crate::window::{self, TitleLook};

pub const MENUS: [&str; 2] = ["&Game", "&Help"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewGame,
    Statistics,
    Options,
    ChangeAppearance,
    Deck(DeckStyle),
    Background(Background),
    Sound,
    Score,
    Exit,
    HelpTopics,
    Quote,
    About,
}

impl Command {
    fn label(self) -> &'static str {
        match self {
            Self::NewGame => "&New Game\tF2",
            Self::Statistics => "S&tatistics\tF4",
            Self::Options => "&Options...\tF5",
            Self::ChangeAppearance => "Change &Appearance\tF7",
            Self::Deck(DeckStyle::Classic) => "Deck: &Classic",
            Self::Deck(DeckStyle::Hearts) => "Deck: &Hearts",
            Self::Deck(DeckStyle::Seasons) => "Deck: &Seasons",
            Self::Deck(DeckStyle::LargePrint) => "Deck: &Large Print",
            Self::Background(Background::ClassicFelt) => "Background: Classic &Felt",
            Self::Background(Background::RedHearts) => "Background: Red &Hearts",
            Self::Background(Background::GreenNature) => "Background: Green &Nature",
            Self::Background(Background::RedFelt) => "Background: &Red Felt",
            Self::Background(Background::BrownFelt) => "Background: &Brown Felt",
            Self::Sound => "&Sound\tF8",
            Self::Score => "S&core...\tF9",
            Self::Exit => "E&xit",
            Self::HelpTopics => "&Help Topics",
            Self::Quote => "&Quote...",
            Self::About => "&About Hearts",
        }
    }
}

use Command::*;
const GAME: &[Option<Command>] = &[Some(NewGame), None, Some(Options), Some(Sound), Some(Score), None, Some(Exit)];
/// Vista/7: no Undo/Hint in Hearts; Statistics F4, Options F5,
/// Change Appearance F7 (measured 2026-12-19).
const VISTA_GAME: &[Option<Command>] = &[
    Some(NewGame),
    None,
    Some(Statistics),
    Some(Options),
    Some(ChangeAppearance),
    Some(Deck(DeckStyle::Classic)),
    Some(Deck(DeckStyle::Hearts)),
    Some(Deck(DeckStyle::Seasons)),
    Some(Deck(DeckStyle::LargePrint)),
    Some(Background(Background::ClassicFelt)),
    Some(Background(Background::RedHearts)),
    Some(Background(Background::GreenNature)),
    Some(Background(Background::RedFelt)),
    Some(Background(Background::BrownFelt)),
    Some(Sound),
    None,
    Some(Exit),
];
const HELP: &[Option<Command>] = &[Some(HelpTopics), None, Some(Quote), Some(About)];

fn entries(menu: usize, vista7: bool) -> &'static [Option<Command>] {
    match menu {
        0 if vista7 => VISTA_GAME,
        0 => GAME,
        1 => HELP,
        _ => &[],
    }
}

pub fn command_at(menu: usize, row: usize, vista7: bool) -> Option<Command> {
    entries(menu, vista7).get(row).copied().flatten()
}

/// What the menus show: whether New Game can be chosen, whether Sound can and is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct States {
    pub vista7: bool,
    pub deck: DeckStyle,
    pub background: Background,
    pub new_game: bool,
    pub sound_available: bool,
    pub sound_on: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Handled,
    Open(usize),
    Run(Command),
    SystemMenu,
}

#[derive(Clone, Debug, Default)]
pub struct MenuBar {
    titles: Vec<Rect>,
    hot: Option<usize>,
    chosen: Option<usize>,
    open: bool,
    keyboard: bool,
}

impl MenuBar {
    pub fn layout(&mut self, fonts: &Fonts) {
        self.titles = window::menu_bar_layout(fonts, &MENUS);
    }

    pub fn titles(&self) -> &[Rect] {
        &self.titles
    }

    pub fn title_rect(&self, menu: usize) -> Option<Rect> {
        self.titles.get(menu).copied()
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        self.titles.iter().position(|r| r.contains(x, y))
    }

    pub fn looks(&self) -> [TitleLook; 2] {
        std::array::from_fn(|i| match (self.chosen, self.hot) {
            (Some(chosen), _) if chosen == i => TitleLook::Chosen,
            (None, Some(hot)) if hot == i => TitleLook::Hot,
            _ => TitleLook::Plain,
        })
    }

    pub fn menu(&self, index: usize, states: States) -> Menu {
        let entries = entries(index, states.vista7)
            .iter()
            .map(|entry| match entry {
                Some(cmd) => MenuEntry {
                    disabled: (*cmd == NewGame && !states.new_game) || (*cmd == Sound && !states.sound_available),
                    mark: match cmd {
                        Deck(deck) if *deck == states.deck => Some(Mark::Bullet),
                        Background(bg) if *bg == states.background => Some(Mark::Bullet),
                        Sound if states.sound_on && states.sound_available => Some(Mark::Check),
                        _ => None,
                    },
                    ..MenuEntry::item(cmd.label(), None)
                },
                None => MenuEntry::separator(),
            })
            .collect();
        let mut menu = Menu::new(entries);
        if self.keyboard && !menu.entries.is_empty() {
            menu.hover = Some(0);
        }
        menu
    }

    pub fn pointer_left(&mut self) -> bool {
        self.hot = None;
        false
    }

    pub fn leave(&mut self) {
        self.chosen = None;
        self.open = false;
        self.keyboard = false;
    }

    pub fn show_menu(&mut self, menu: Option<usize>) {
        if let Some(i) = menu {
            self.chosen = Some(i);
            self.open = true;
        } else {
            self.leave();
        }
    }

    pub fn back_to_bar(&mut self, menu: usize) {
        self.chosen = Some(menu);
        self.open = false;
        self.keyboard = true;
    }

    pub fn reached_by_keyboard(&mut self, keyboard: bool) {
        self.keyboard = keyboard;
    }

    pub fn menu_key(&mut self) {
        if self.chosen.is_some() {
            self.leave();
        } else {
            self.back_to_bar(0);
        }
    }

    fn open_by_keyboard(&mut self, menu: usize) -> MenuAction {
        self.reached_by_keyboard(true);
        MenuAction::Open(menu)
    }

    pub fn access(&mut self, ch: char) -> Option<MenuAction> {
        match ch.to_ascii_lowercase() {
            'g' => Some(self.open_by_keyboard(0)),
            'h' => Some(self.open_by_keyboard(1)),
            ' ' => Some(MenuAction::SystemMenu),
            _ => None,
        }
    }

    pub fn typed(&mut self, ch: char) -> Option<MenuAction> {
        if self.chosen.is_some() && !self.open && ch.is_ascii_alphabetic() { self.access(ch) } else { None }
    }

    pub fn key(&mut self, key: Key, mods: Mods, states: States) -> Option<MenuAction> {
        if self.open {
            return Some(MenuAction::Handled);
        }
        if let Some(i) = self.chosen {
            match key {
                Key::Left | Key::Right => self.chosen = Some((i + 1) % MENUS.len()),
                Key::Up | Key::Down | Key::Enter => return Some(self.open_by_keyboard(i)),
                Key::Modifier => {}
                Key::Other(vk) if (u16::from(b'A')..=u16::from(b'Z')).contains(&vk) => {}
                _ => self.leave(),
            }
            return Some(MenuAction::Handled);
        }
        if mods.ctrl {
            return None;
        }
        // HEARTSACCEL: F1 (and Shift+F1), F2, F7, F8, F9; a grayed command's key does nothing.
        match key {
            Key::Other(0x70) => Some(MenuAction::Run(HelpTopics)),
            Key::Other(0x71) if states.new_game => Some(MenuAction::Run(NewGame)),
            Key::Other(0x76) if !mods.shift => Some(MenuAction::Run(Options)),
            Key::Other(0x77) if !mods.shift && states.sound_available => Some(MenuAction::Run(Sound)),
            Key::Other(0x78) if !mods.shift => Some(MenuAction::Run(Score)),
            Key::Other(0x71 | 0x77) => Some(MenuAction::Handled),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menus_are_heartsmenu_and_follow_the_game() {
        let bar = MenuBar::default();
        let playing = States { new_game: false, sound_available: true, sound_on: true, ..States::default() };
        let game = bar.menu(0, playing);
        assert_eq!(game.entries[0].label, "&New Game\tF2");
        assert!(game.entries[0].disabled, "New Game is grayed while a game is played");
        assert!(game.entries[3].mark.is_some(), "Sound is checked while on");
        assert!(!bar.menu(0, States { sound_on: false, ..playing }).entries[3].mark.is_some());
        assert_eq!(command_at(0, 4, false), Some(Score));
        assert_eq!(command_at(1, 3, false), Some(About));
        assert_eq!(bar.menu(1, playing).entries[2].label, "&Quote...");
    }

    #[test]
    fn the_function_keys_are_heartsaccel() {
        let mut bar = MenuBar::default();
        let s = States { new_game: false, sound_available: true, sound_on: true, ..States::default() };
        let m = Mods::default();
        assert_eq!(bar.key(Key::Other(0x76), m, s), Some(MenuAction::Run(Options)));
        assert_eq!(bar.key(Key::Other(0x77), m, s), Some(MenuAction::Run(Sound)));
        assert_eq!(bar.key(Key::Other(0x78), m, s), Some(MenuAction::Run(Score)));
        assert_eq!(bar.key(Key::Other(0x71), m, s), Some(MenuAction::Handled), "F2 does nothing mid-game");
        assert_eq!(bar.key(Key::Other(0x71), m, States { new_game: true, ..s }), Some(MenuAction::Run(NewGame)));
    }
}
