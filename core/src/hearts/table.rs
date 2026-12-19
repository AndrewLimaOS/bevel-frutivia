//! Hearts' window: the table, its cards and the game played on it, as the Windows 98 Reference PC
//! shows The Microsoft Hearts Network (`win98-truecolor-hearts-*`; Windows 95's program is the
//! same, its window frame the 95 look's). Every place below was read off those captures, in the
//! window's own pixels (the window at the screen's top left): a 540 x 480 window that cannot be
//! made bigger, the table's green 007F00 from (3, 41) to (536, 449), the status line's sunken box
//! below it.
//!
//! How the game moves (measured with bursts of screens 17 ms apart, private/decisions.md,
//! "Hearts"): the person's card goes to the middle at once; a computer player's card slides there
//! at the chosen speed; a full trick stays 2.2 seconds, then its cards slide one by one towards
//! the player who took it; the next trick starts at once. Passing moves no card across the table:
//! the three cards leave the hand and the three received appear in it, raised, until OK.
// Seats are numbers that index several tables at once.
#![allow(clippy::needless_range_loop)]

use crate::card_games::Appearance;
use crate::colors16;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{Effect, Form, Key, Mods, Press};
use crate::paint::Menu;
use crate::solitaire::game::Suit;
use crate::text::Fonts;
use crate::theme::{Era, Theme};
use crate::window::{self, ButtonLook, Frame, TitleButton, TitleLook};

use super::ai::{self, View};
use super::art;
use super::audio::Cue;
use super::game::{self, Card, HAND, HUMAN, PLAYERS, Pass, Random, Trick};
use super::menu::{Command, MENUS, MenuAction, MenuBar, States};
use super::state::Speed;

pub const TITLE: &str = "The Microsoft Hearts Network";
pub const SIZE: (i32, i32) = (540, 480);
/// The table: client (3, 41) to the status area.
pub const TABLE: Rect = Rect { x: 3, y: 41, w: 534, h: 409 };
const FELT: u32 = 0x007F00;
/// The status line's box: shadow 7F7F7F above and left, white below and right.
const STATUS_BOX: Rect = Rect { x: 7, y: 453, w: 526, h: 21 };
const STATUS_TEXT: (i32, i32) = (14, 457);
/// The Pass / OK button.
pub const BUTTON: Rect = Rect { x: 218, y: 286, w: 105, h: 28 };
const BUTTON_FOCUS: Rect = Rect { x: 225, y: 289, w: 90, h: 22 };
const BUTTON_TEXT_Y: i32 = 291;
/// Card spacing in a hand.
const PITCH: i32 = 15;
/// The person's selected (and received) cards stand this much higher.
const RAISE: i32 = 20;
/// Each seat's first card place, and whether its hand runs across or down.
const HANDS: [(i32, i32, bool); PLAYERS] = [(144, 351, true), (12, 107, false), (144, 44, true), (457, 107, false)];
/// Where each seat's card lies in the trick.
const TRICK: [(i32, i32); PLAYERS] = [(230, 227), (205, 192), (240, 167), (265, 202)];
/// The names' places (the letters' cell: their ink starts one right and two down).
const NAMES: [(i32, i32); PLAYERS] = [(99, 431), (14, 91), (398, 44), (500, 383)];
/// How the original placed and cut a long name (15 W's for all four on the 98 Reference PC,
/// `win98-truecolor-hearts-longnames-deal-at44`; the review of 2026-12-05, F3): the person's and
/// the right-hand player's names end where "Player" and "Ben" end (a longer one grows to the
/// left), the other two start at their place; each is cut at the edge of its side of the table:
/// x 3 to 143 on the left (before the top hand), 396 to 536 on the right (after the person's).
const ENDS_AT: [Option<&str>; PLAYERS] = [Some("Player"), None, None, Some("Ben")];
const NAME_SIDES: [Rect; PLAYERS] = [
    Rect { x: 3, y: TABLE.y, w: 141, h: TABLE.h },
    Rect { x: 3, y: TABLE.y, w: 141, h: TABLE.h },
    Rect { x: 396, y: TABLE.y, w: 141, h: TABLE.h },
    Rect { x: 396, y: TABLE.y, w: 141, h: TABLE.h },
];
/// After the hand, the point cards a horizontal pile ends at (its last card's right edge), and the
/// middle of a vertical pile.
const PILE_END_X: i32 = 320;
const PILE_MIDDLE_Y: i32 = 245;
/// A full trick stays this long before it is taken away.
const TRICK_PAUSE: u32 = 2200;
/// After a card slides, the next player's card starts this much later; between the taken cards.
const PLAY_GAP: u32 = 35;
const COLLECT_GAP: u32 = 130;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Icon,
    Minimize,
    Maximize,
    Close,
    Menu(usize),
    Table,
    Button,
    TitleMenu,
    KeyMenu,
    Ask(Command),
}

/// What the program must do after a tick or a click: play a sound, show the score sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Sound(Cue),
    HandOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Choosing three cards to pass.
    Passing,
    /// The received cards stand raised; OK takes them.
    Accept,
    /// Tricks are being played.
    Playing,
    /// A full trick waits to be taken, until the clock reaches `until`.
    Shown { until: u32 },
    /// The trick's cards slide to who took it, one by one.
    Collecting { winner: usize, next: usize, at: u32 },
    /// The hand is over: the point cards lie face up and the score sheet is shown.
    HandOver,
    /// Someone reached 100.
    GameOver,
}

/// What the person still has to see once a hand is over, kept by the game itself (the review of
/// 2026-12-05, F1: a score sheet closed by anything but its own button, a change of the bar's
/// look for one, left the game waiting for ever): the score sheet, then at the game's end the
/// question "Do you want to play again?". The program shows what is owed whenever it is not up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owed {
    Nothing,
    Sheet,
    PlayAgain,
}

/// A card sliding across the table.
#[derive(Clone, Copy, Debug)]
struct Slide {
    card: Option<Card>,
    from: (i32, i32),
    to: (i32, i32),
    start: u32,
    length: u32,
}

impl Slide {
    fn at(&self, now: u32) -> (i32, i32) {
        let t = if self.length == 0 {
            1.0
        } else {
            (f64::from(now.saturating_sub(self.start)) / f64::from(self.length)).min(1.0)
        };
        let lerp = |a: i32, b: i32| a + (f64::from(b - a) * t).round() as i32;
        (lerp(self.from.0, self.to.0), lerp(self.from.1, self.to.1))
    }

    fn done(&self, now: u32) -> bool {
        now >= self.start + self.length
    }
}

pub struct HeartsWindow {
    pub era: Era,
    /// The person's name, then the three computer players'.
    pub names: [String; PLAYERS],
    pub speed: Speed,
    pub sound: bool,
    /// Vista/7: West/North/East, appearance backgrounds.
    pub vista7: bool,
    pub appearance: Appearance,
    pub phase: Phase,
    /// Each seat's thirteen card places; a played card leaves its place empty.
    pub slots: [[Option<Card>; HAND]; PLAYERS],
    /// The person's raised places (chosen to pass, or just received).
    pub raised: [bool; HAND],
    /// The places of the cards each computer player chose to pass (shown as small dots).
    pub passing: [Vec<usize>; PLAYERS],
    pub trick: Trick,
    pub first: bool,
    pub broken: bool,
    pub played: Vec<Card>,
    pub taken: [i32; PLAYERS],
    /// The point cards each seat took this hand, in the order taken.
    pub pile: [Vec<Card>; PLAYERS],
    /// The totals after each hand.
    pub history: Vec<[i32; PLAYERS]>,
    pub hand_no: usize,
    pub refusal: Option<String>,
    /// What the person has still to see after the hand (the score sheet, the question).
    pub owed: Owed,
    random: Random,
    slide: Option<Slide>,
    /// The milliseconds the game has run (the host's timer moves it).
    now: u32,
    /// When the next computer move may start.
    wait_until: u32,
    events: Vec<Event>,
    menus: MenuBar,
    pub menu_open: bool,
    active: bool,
    pressed: Option<Part>,
    icon: Icon,
}

impl HeartsWindow {
    pub fn new(era: Era, names: [String; PLAYERS], speed: Speed, sound: bool, seed: u64) -> HeartsWindow {
        let mut w = HeartsWindow {
            era,
            names,
            speed,
            sound,
            vista7: false,
            appearance: Appearance::default(),
            phase: Phase::Passing,
            slots: [[None; HAND]; PLAYERS],
            raised: [false; HAND],
            passing: Default::default(),
            trick: Trick::new(0),
            first: true,
            broken: false,
            played: Vec::new(),
            taken: [0; PLAYERS],
            pile: Default::default(),
            history: Vec::new(),
            hand_no: 0,
            refusal: None,
            owed: Owed::Nothing,
            random: Random::new(seed),
            slide: None,
            now: 0,
            wait_until: 0,
            events: Vec::new(),
            menus: MenuBar::default(),
            menu_open: false,
            active: true,
            pressed: None,
            icon: art::icon(era, 16),
        };
        w.deal();
        w
    }

    /// Vista/7 look: the computer seats are West, North and East.
    pub fn set_vista7(&mut self, vista7: bool) {
        self.vista7 = vista7;
        if vista7 {
            self.names[1] = "West".to_string();
            self.names[2] = "North".to_string();
            self.names[3] = "East".to_string();
        }
    }

    pub fn set_era(&mut self, era: Era) {
        self.era = era;
        self.icon = art::icon(era, 16);
        self.menus.leave();
    }

    /// The totals so far.
    pub fn totals(&self) -> [i32; PLAYERS] {
        self.history.last().copied().unwrap_or([0; PLAYERS])
    }

    fn hand(&self, seat: usize) -> Vec<Card> {
        self.slots[seat].iter().flatten().copied().collect()
    }

    pub fn pass(&self) -> Pass {
        Pass::for_hand(self.hand_no)
    }

    /// Deals the next hand; the computer players choose their passes at once.
    pub fn deal(&mut self) {
        let hands = game::deal(&mut self.random);
        for (seat, hand) in hands.iter().enumerate() {
            self.slots[seat] = [None; HAND];
            for (i, &card) in hand.iter().enumerate() {
                self.slots[seat][i] = Some(card);
            }
        }
        self.raised = [false; HAND];
        self.trick = Trick::new(0);
        self.first = true;
        self.broken = false;
        self.played.clear();
        self.taken = [0; PLAYERS];
        self.pile = Default::default();
        self.refusal = None;
        self.slide = None;
        self.passing = Default::default();
        if self.pass() == Pass::Keep {
            self.start_play();
            return;
        }
        for seat in 1..PLAYERS {
            let chosen = ai::choose_pass(&hands[seat]);
            self.passing[seat] = chosen.iter().filter_map(|c| hands[seat].iter().position(|h| h == c)).collect();
        }
        self.phase = Phase::Passing;
    }

    /// A new game: the totals start again at nothing (Game > New Game, once a game is over).
    pub fn new_game(&mut self) {
        self.history.clear();
        self.hand_no = 0;
        self.owed = Owed::Nothing;
        self.deal();
    }

    fn do_pass(&mut self) {
        let pass = self.pass();
        let mut given: [Vec<Card>; PLAYERS] = Default::default();
        given[HUMAN] = (0..HAND).filter(|&i| self.raised[i]).filter_map(|i| self.slots[HUMAN][i]).collect();
        for seat in 1..PLAYERS {
            given[seat] = self.passing[seat].iter().filter_map(|&i| self.slots[seat][i]).collect();
        }
        let mut hands: [Vec<Card>; PLAYERS] = std::array::from_fn(|s| self.hand(s));
        for seat in 0..PLAYERS {
            hands[seat].retain(|c| !given[seat].contains(c));
        }
        for seat in 0..PLAYERS {
            hands[pass.to(seat)].extend_from_slice(&given[seat]);
        }
        let received: Vec<Card> = given[(HUMAN + PLAYERS - (pass.to(HUMAN) - HUMAN)) % PLAYERS].clone();
        for (seat, hand) in hands.iter_mut().enumerate() {
            game::sort(hand);
            self.slots[seat] = [None; HAND];
            for (i, &c) in hand.iter().enumerate() {
                self.slots[seat][i] = Some(c);
            }
        }
        self.raised = std::array::from_fn(|i| self.slots[HUMAN][i].is_some_and(|c| received.contains(&c)));
        self.passing = Default::default();
        self.phase = Phase::Accept;
    }

    fn start_play(&mut self) {
        self.raised = [false; HAND];
        let leader = (0..PLAYERS).find(|&s| self.slots[s].contains(&Some(Card::TWO_OF_CLUBS))).unwrap_or(HUMAN);
        self.trick = Trick::new(leader);
        self.phase = Phase::Playing;
        self.wait_until = self.now + PLAY_GAP;
    }

    fn whose_turn(&self) -> Option<usize> {
        (self.phase == Phase::Playing && self.slide.is_none() && !self.trick.full()).then(|| self.trick.next())
    }

    /// A card leaves `seat`'s place `i` for the trick; a computer's slides there.
    fn play(&mut self, seat: usize, i: usize) {
        let Some(card) = self.slots[seat][i].take() else { return };
        if card.suit == Suit::Hearts && !self.broken {
            self.broken = true;
            self.events.push(Event::Sound(Cue::HeartsBroken));
        }
        if card == Card::QUEEN_OF_SPADES {
            self.events.push(Event::Sound(Cue::Queen));
        }
        if seat == HUMAN {
            self.trick.cards[seat] = Some(card);
            self.after_card();
        } else {
            let from = card_place(seat, i, false);
            let to = TRICK[seat];
            self.slide = Some(Slide { card: Some(card), from, to, start: self.now, length: self.length(from, to) });
            self.trick.cards[seat] = Some(card);
        }
    }

    fn after_card(&mut self) {
        if self.trick.full() {
            self.phase = Phase::Shown { until: self.now + TRICK_PAUSE };
        } else {
            self.wait_until = self.now + PLAY_GAP;
        }
    }

    fn length(&self, from: (i32, i32), to: (i32, i32)) -> u32 {
        let d = f64::from((to.0 - from.0).pow(2) + (to.1 - from.1).pow(2)).sqrt();
        (d / self.speed.pixels_per_ms()).round() as u32
    }

    /// Where a taken card slides to: off the table towards who took it.
    fn collect_target(winner: usize, from: (i32, i32)) -> (i32, i32) {
        match winner {
            0 => (from.0, TABLE.bottom()),
            1 => (TABLE.x - art::WIDTH, from.1),
            2 => (from.0, TABLE.y - art::HEIGHT),
            _ => (TABLE.right(), from.1),
        }
    }

    /// Moves the game on by `ms` milliseconds; true when the table must be painted again.
    pub fn tick(&mut self, ms: u32) -> bool {
        if self.menu_open {
            return false;
        }
        self.now += ms;
        let mut changed = false;
        if let Some(slide) = self.slide {
            changed = true;
            if slide.done(self.now) {
                self.slide = None;
                if matches!(self.phase, Phase::Playing) {
                    self.after_card();
                }
            } else {
                return true;
            }
        }
        match self.phase {
            Phase::Playing => {
                if let Some(seat) = self.whose_turn()
                    && seat != HUMAN
                    && self.now >= self.wait_until
                {
                    let hand = self.hand(seat);
                    let card = ai::choose_play(&View {
                        seat,
                        hand: &hand,
                        trick: &self.trick,
                        first: self.first,
                        broken: self.broken,
                        played: &self.played,
                        taken: self.taken,
                    });
                    if let Some(i) = self.slots[seat].iter().position(|&c| c == Some(card)) {
                        self.play(seat, i);
                    }
                    changed = true;
                }
            }
            Phase::Shown { until } if self.now >= until => {
                let winner = self.trick.winner().unwrap_or(HUMAN);
                self.phase = Phase::Collecting { winner, next: 0, at: self.now };
                changed = true;
            }
            Phase::Collecting { winner, next, at } if self.now >= at => {
                let order = self.trick.played();
                if let Some(&(seat, card)) = order.get(next) {
                    let from = TRICK[seat];
                    let to = Self::collect_target(winner, from);
                    self.slide =
                        Some(Slide { card: Some(card), from, to, start: self.now, length: self.length(from, to) });
                    self.phase = Phase::Collecting {
                        winner,
                        next: next + 1,
                        at: self.now + self.length(from, to) + COLLECT_GAP,
                    };
                    // Remember the card for the score while it slides away.
                    self.played.push(card);
                    if card.is_point() {
                        self.taken[winner] += card.points();
                        self.pile[winner].push(card);
                    }
                } else {
                    self.end_trick(winner);
                }
                changed = true;
            }
            _ => {}
        }
        changed
    }

    fn end_trick(&mut self, winner: usize) {
        self.first = false;
        if self.slots.iter().all(|s| s.iter().all(Option::is_none)) {
            let score = game::hand_score(self.taken);
            let mut totals = self.totals();
            for s in 0..PLAYERS {
                totals[s] += score[s];
            }
            self.history.push(totals);
            self.phase =
                if totals.iter().any(|&t| t >= game::GAME_OVER_AT) { Phase::GameOver } else { Phase::HandOver };
            self.owed = Owed::Sheet;
            self.events.push(Event::HandOver);
        } else {
            self.trick = Trick::new(winner);
            self.phase = Phase::Playing;
            self.wait_until = self.now + PLAY_GAP;
        }
    }

    /// The person closed the score sheet (its OK, its Close box, Esc; whichever sheet is up, also
    /// one Score... opened): the game leads on as the original's OK did, from the game's own
    /// state, not from which window was closed: after a hand the next is dealt; at the game's end
    /// the question is owed. A sheet closed while nothing is owed changes nothing.
    pub fn sheet_closed(&mut self) {
        if self.owed != Owed::Sheet {
            return;
        }
        match self.phase {
            Phase::HandOver => {
                self.owed = Owed::Nothing;
                self.hand_no += 1;
                self.deal();
            }
            Phase::GameOver => self.owed = Owed::PlayAgain,
            _ => self.owed = Owed::Nothing,
        }
    }

    /// "Do you want to play again?" answered: Yes starts a new game; No leaves the finished game
    /// on the table, with New Game on the menu.
    pub fn play_again(&mut self, yes: bool) {
        if self.owed != Owed::PlayAgain {
            return;
        }
        self.owed = Owed::Nothing;
        if yes {
            self.new_game();
        }
    }

    /// What the program must show now: what is owed, when neither the score sheet nor another
    /// dialog of the game is up (a sheet closed by a change of look comes back in the new look; a
    /// sheet waits until Options or About, opened during the last trick, is closed).
    pub fn to_show(&self, sheet_up: bool, dialog_up: bool) -> Option<Owed> {
        match self.owed {
            Owed::Nothing => None,
            owed => (!sheet_up && !dialog_up).then_some(owed),
        }
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn game_over(&self) -> bool {
        self.phase == Phase::GameOver
    }

    pub fn status(&self) -> String {
        if let Some(r) = &self.refusal {
            return r.clone();
        }
        match self.phase {
            Phase::Passing => format!("Select three cards to pass to {}.", self.names[self.pass().to(HUMAN)]),
            Phase::Accept => "Press OK to accept cards.".into(),
            Phase::HandOver | Phase::GameOver => "Score".into(),
            _ => match self.waiting_for() {
                HUMAN => "Select a card to play.".into(),
                seat => format!("Waiting for {} to move...", self.names[seat]),
            },
        }
    }

    /// Whose move the status line names. The original moves its line on only when a card has
    /// landed: while a computer's card slides it still names that player, and while a full trick
    /// waits and is taken away it keeps naming the trick's last player ("Select a card to play."
    /// when that was the person); the winner is named once the trick is gone and the next one
    /// starts (the review of 2026-12-05, F4; seen in three bursts on the 98 Reference PC,
    /// decisions.md, "Hearts").
    fn waiting_for(&self) -> usize {
        let sliding = self.phase == Phase::Playing && self.slide.is_some();
        let full = matches!(self.phase, Phase::Shown { .. } | Phase::Collecting { .. });
        match self.trick.played().last() {
            Some(&(seat, _)) if sliding || full => seat,
            _ => self.trick.next(),
        }
    }

    pub fn menu_states(&self) -> States {
        States {
            vista7: self.vista7,
            deck: self.appearance.deck,
            background: self.appearance.background,
            new_game: self.game_over(),
            sound_available: true,
            sound_on: self.sound,
        }
    }

    pub fn menu(&self, index: usize) -> Menu {
        self.menus.menu(index, self.menu_states())
    }

    pub fn title_rect(&self, index: usize) -> Option<Rect> {
        self.menus.title_rect(index)
    }

    pub fn show_menu(&mut self, menu: Option<usize>) {
        self.menu_open = menu.is_some();
        self.menus.show_menu(menu);
    }

    pub fn back_to_bar(&mut self, index: usize) {
        self.menus.back_to_bar(index);
    }

    pub fn reached_by_keyboard(&mut self, keyboard: bool) {
        self.menus.reached_by_keyboard(keyboard);
    }

    fn button_shown(&self) -> Option<(&'static str, bool)> {
        match self.phase {
            Phase::Passing => Some((self.pass().button(), self.raised.iter().filter(|&&r| r).count() == 3)),
            Phase::Accept => Some(("OK", true)),
            _ => None,
        }
    }

    fn press_button(&mut self) {
        match self.phase {
            Phase::Passing if self.raised.iter().filter(|&&r| r).count() == 3 => self.do_pass(),
            Phase::Accept => self.start_play(),
            _ => {}
        }
    }

    /// The person's card place under (x, y): the card on top there.
    fn human_slot_at(&self, x: i32, y: i32) -> Option<usize> {
        (0..HAND).rev().find(|&i| {
            self.slots[HUMAN][i].is_some() && {
                let (cx, cy) = card_place(HUMAN, i, self.raised[i]);
                Rect::new(cx, cy, art::WIDTH, art::HEIGHT).contains(x, y)
            }
        })
    }

    fn click_table(&mut self, x: i32, y: i32) {
        if self.button_shown().is_some() && BUTTON.contains(x, y) {
            return;
        }
        let Some(i) = self.human_slot_at(x, y) else { return };
        match self.phase {
            Phase::Passing => {
                let count = self.raised.iter().filter(|&&r| r).count();
                if self.raised[i] || count < 3 {
                    self.raised[i] = !self.raised[i];
                }
            }
            Phase::Playing if self.whose_turn() == Some(HUMAN) => {
                let card = self.slots[HUMAN][i].unwrap();
                match game::check(card, &self.hand(HUMAN), &self.trick, self.first, self.broken) {
                    Ok(()) => {
                        self.refusal = None;
                        self.play(HUMAN, i);
                    }
                    Err(why) => self.refusal = Some(why.message()),
                }
            }
            _ => {}
        }
    }

    /// Plays the person's first legal card (tests and the live trial's test messages).
    pub fn play_first_legal(&mut self) -> bool {
        if self.whose_turn() != Some(HUMAN) {
            return false;
        }
        let hand = self.hand(HUMAN);
        let legal = game::legal(&hand, &self.trick, self.first, self.broken);
        let Some(card) = legal.first() else { return false };
        let i = self.slots[HUMAN].iter().position(|&c| c == Some(*card)).unwrap();
        self.play(HUMAN, i);
        true
    }

    /// Chooses the person's three rightmost cards and presses Pass (tests).
    pub fn pass_rightmost(&mut self) {
        if self.phase == Phase::Passing {
            self.raised = std::array::from_fn(|i| i >= HAND - 3);
            self.do_pass();
        }
        if self.phase == Phase::Accept {
            self.start_play();
        }
    }

    fn title_buttons(&self) -> [ButtonLook; 3] {
        let look = |button, part| ButtonLook {
            button,
            rect: window::title_button_rect(SIZE.0, button),
            pressed: self.pressed == Some(part),
            enabled: part != Part::Maximize,
        };
        [
            look(TitleButton::Minimize, Part::Minimize),
            look(TitleButton::Maximize, Part::Maximize),
            look(TitleButton::Close, Part::Close),
        ]
    }
}

/// Where a seat's card place `i` lies (the person's raised places stand higher).
pub fn card_place(seat: usize, i: usize, raised: bool) -> (i32, i32) {
    let (x, y, across) = HANDS[seat];
    let d = PITCH * i as i32;
    if across { (x + d, y - if raised { RAISE } else { 0 }) } else { (x, y + d) }
}

/// The small white dot beside a computer player's card place chosen to pass.
fn dot_place(seat: usize, i: usize) -> (i32, i32) {
    let (x, y) = card_place(seat, i, false);
    match seat {
        1 => (x + 74, y + 7),
        2 => (x + 64, y + 99),
        _ => (x - 3, y + 89),
    }
}

/// The letters of the names and the button: MS Sans Serif 10pt bold, as MSHEARTS.EXE's string table
/// asks ("MS Sans Serif", 13); the look's bold where they cannot be read.
fn big_bold<'a>(fonts: &'a Fonts) -> &'a crate::text::Font {
    static BIG: std::sync::OnceLock<Option<crate::text::Font>> = std::sync::OnceLock::new();
    BIG.get_or_init(|| crate::text::stored("MS Sans Serif", 13, true)).as_ref().unwrap_or(fonts.bold)
}

/// A color of the table in the screen's depth.
fn shade(theme: &Theme, era: Era, rgb: u32) -> u32 {
    let c = 0xFF00_0000 | rgb;
    if theme.depth.reduced() { colors16::convert(era, c) } else { c }
}

impl HeartsWindow {
    fn paint_table(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let felt = if self.vista7 {
            self.appearance.background.color()
        } else {
            shade(theme, self.era, FELT)
        };
        fb.fill(TABLE, felt);
        let black = shade(theme, self.era, 0x000000);
        let white = shade(theme, self.era, 0xFFFFFF);
        // The hands: the person's left to right, each card over the one before; Pauline's top to
        // bottom likewise; Michele's and Ben's from their own side, so their first card is on top.
        let hand_end = matches!(self.phase, Phase::HandOver | Phase::GameOver);
        if !hand_end {
            for seat in 0..PLAYERS {
                let order: Vec<usize> = if seat >= 2 { (0..HAND).rev().collect() } else { (0..HAND).collect() };
                for i in order {
                    let Some(card) = self.slots[seat][i] else { continue };
                    let (x, y) = card_place(seat, i, seat == HUMAN && self.raised[i]);
                    if seat == HUMAN {
                        art::face(fb, x, y, self.era, card);
                    } else {
                        art::back(fb, x, y);
                    }
                }
                if self.phase == Phase::Passing {
                    for &i in &self.passing[seat] {
                        let (x, y) = dot_place(seat, i);
                        fb.fill(Rect::new(x, y, 2, 2), white);
                    }
                }
            }
        } else {
            for seat in 0..PLAYERS {
                let n = self.pile[seat].len() as i32;
                for (k, &card) in self.pile[seat].iter().enumerate() {
                    let k = k as i32;
                    let (x, y) = match seat {
                        0 | 2 => (PILE_END_X - art::WIDTH - PITCH * (n - 1) + PITCH * k, HANDS[seat].1),
                        _ => (HANDS[seat].0, PILE_MIDDLE_Y - (PITCH * (n - 1) + art::HEIGHT) / 2 + PITCH * k),
                    };
                    art::face(fb, x, y, self.era, card);
                }
            }
        }
        // The trick, in the order played; a sliding card over everything.
        let sliding = self.slide.and_then(|s| s.card);
        let gone = if let Phase::Collecting { next, .. } = self.phase { next } else { 0 };
        for (k, (seat, card)) in self.trick.played().into_iter().enumerate() {
            if Some(card) == sliding || k < gone {
                continue;
            }
            let (x, y) = TRICK[seat];
            art::face(fb, x, y, self.era, card);
        }
        if let Some(slide) = self.slide
            && let Some(card) = slide.card
        {
            let (x, y) = slide.at(self.now);
            let mut part = Framebuffer::new(art::WIDTH, art::HEIGHT, 0);
            art::face(&mut part, 0, 0, self.era, card);
            blit_clipped(fb, &part, x, y, TABLE);
        }
        let bold = big_bold(fonts);
        for (seat, name) in self.names.iter().enumerate() {
            let (x, y) = NAMES[seat];
            let x = ENDS_AT[seat].map_or(x, |shown| x + bold.measure(shown) - bold.measure(name));
            draw_clipped(fb, bold, (x, y), name, black, NAME_SIDES[seat]);
        }
        if let Some((label, enabled)) = self.button_shown() {
            let c = &theme.colors;
            fb.fill(BUTTON, c.face);
            crate::dialog::raised(fb, BUTTON, c);
            let bold = big_bold(fonts);
            let w = bold.measure(label);
            let x = BUTTON.x + (BUTTON.w - w) / 2;
            if enabled {
                bold.draw(fb, x, BUTTON_TEXT_Y, label, c.text);
                crate::dialog::focus_dots(fb, BUTTON_FOCUS, (BUTTON_FOCUS.x, BUTTON_FOCUS.y), c.text);
            } else {
                bold.draw(fb, x + 1, BUTTON_TEXT_Y + 1, label, c.etch);
                bold.draw(fb, x, BUTTON_TEXT_Y, label, c.shadow);
            }
        }
    }

    fn paint_status(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let c = &theme.colors;
        let edge = shade(theme, self.era, 0x7F7F7F);
        let b = STATUS_BOX;
        fb.hline(b.x, b.y, b.w, edge);
        fb.vline(b.x, b.y, b.h, edge);
        fb.hline(b.x, b.bottom() - 1, b.w, c.highlight);
        fb.vline(b.right() - 1, b.y, b.h, c.highlight);
        fonts.regular.draw(fb, STATUS_TEXT.0, STATUS_TEXT.1, &self.status(), c.text);
    }
}

/// Draws `text` with its cell at `(x, y)`, only where it falls inside `clip` (a long name is cut at
/// the edge of its place, as the original cut it).
pub(super) fn draw_clipped(
    fb: &mut Framebuffer,
    font: &crate::text::Font,
    (x, y): (i32, i32),
    text: &str,
    color: u32,
    clip: Rect,
) {
    // Room for a letter's ink reaching outside its advance.
    const PAD: i32 = 4;
    let mut part = Framebuffer::new(font.measure(text) + 2 * PAD, font.height, 0);
    font.draw(&mut part, PAD, 0, text, color);
    blit_clipped(fb, &part, x - PAD, y, clip);
}

/// Copies `part` to (x, y), only where it falls inside `clip`.
fn blit_clipped(fb: &mut Framebuffer, part: &Framebuffer, x: i32, y: i32, clip: Rect) {
    for dy in 0..part.height {
        for dx in 0..part.width {
            let (px, py) = (x + dx, y + dy);
            let p = part.get(dx, dy);
            if clip.contains(px, py) && p >> 24 != 0 {
                fb.set(px, py, p);
            }
        }
    }
}

fn menu_effect(action: Option<MenuAction>) -> Vec<Effect<Part>> {
    match action {
        Some(MenuAction::Open(index)) => vec![Effect::Activate(Part::Menu(index))],
        Some(MenuAction::Run(command)) => vec![Effect::Activate(Part::Ask(command))],
        Some(MenuAction::SystemMenu) => vec![Effect::Activate(Part::KeyMenu)],
        _ => Vec::new(),
    }
}

impl Form for HeartsWindow {
    type Part = Part;

    fn title(&self) -> &str {
        TITLE
    }
    fn size(&self) -> (i32, i32) {
        SIZE
    }
    fn layout(&mut self, fonts: &Fonts) {
        self.menus.layout(fonts);
    }

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let buttons = self.title_buttons();
        window::paint_frame(
            fb,
            theme,
            fonts,
            &Frame { era: self.era, title: TITLE, icon: Some(&self.icon), active: self.active, buttons: &buttons },
        );
        let looks: [TitleLook; 2] = self.menus.looks();
        window::paint_menu_bar(fb, theme, fonts, self.era, &MENUS, self.menus.titles(), &looks, true, self.active);
        self.paint_table(fb, theme, fonts);
        self.paint_status(fb, theme, fonts);
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        if let Some(i) = self.menus.hit(x, y) {
            return Some(Part::Menu(i));
        }
        if self.button_shown().is_some() && BUTTON.contains(x, y) {
            return Some(Part::Button);
        }
        [Part::Icon, Part::Minimize, Part::Maximize, Part::Close, Part::Table]
            .into_iter()
            .find(|&p| self.rect(p).is_some_and(|r| r.contains(x, y)))
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        Some(match part {
            Part::Icon => Rect::new(window::FRAME + 2, window::FRAME + 1, 16, 16),
            Part::Minimize => window::title_button_rect(SIZE.0, TitleButton::Minimize),
            Part::Maximize => window::title_button_rect(SIZE.0, TitleButton::Maximize),
            Part::Close => window::title_button_rect(SIZE.0, TitleButton::Close),
            Part::Menu(i) => return self.title_rect(i),
            Part::Table => TABLE,
            Part::Button => BUTTON,
            _ => return None,
        })
    }

    fn enabled(&self, part: Part) -> bool {
        match part {
            Part::Maximize => false,
            Part::Button => self.button_shown().is_some_and(|(_, e)| e),
            _ => true,
        }
    }
    fn focus(&self) -> Part {
        Part::Table
    }
    fn set_focus(&mut self, _part: Part) {}
    fn tab_stops(&self) -> Vec<Part> {
        Vec::new()
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }
    fn show_keys(&mut self) {}
    fn enter(&self) -> Part {
        Part::Table
    }
    fn escape(&self) -> Part {
        Part::Table
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        let states = self.menu_states();
        if let Some(action) = self.menus.key(key, mods, states) {
            return Some(menu_effect(Some(action)));
        }
        // Enter or Space press the Pass / OK button when it can be pressed.
        if matches!(key, Key::Enter | Key::Space) && self.enabled(Part::Button) && self.button_shown().is_some() {
            self.press_button();
        }
        Some(Vec::new())
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        menu_effect(self.menus.access(ch))
    }
    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        menu_effect(self.menus.typed(ch))
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        Vec::new()
    }
    fn menu_key(&mut self) -> Vec<Effect<Part>> {
        self.menus.menu_key();
        Vec::new()
    }

    fn press(&mut self, part: Option<Part>, x: i32, y: i32) -> Press<Part> {
        self.menus.leave();
        match part {
            Some(Part::Button) if self.enabled(Part::Button) => Press::Hold(Part::Button),
            Some(Part::Table) => {
                self.click_table(x, y);
                Press::Done
            }
            Some(p @ (Part::Minimize | Part::Close)) => Press::Hold(p),
            Some(Part::Maximize) => Press::Done,
            Some(p @ (Part::Icon | Part::Menu(_))) => Press::Act(p),
            None => Press::Nothing,
            _ => Press::Done,
        }
    }

    fn release(&mut self, part: Part) -> Vec<Effect<Part>> {
        if part == Part::Button {
            self.press_button();
            return Vec::new();
        }
        vec![Effect::Activate(part)]
    }

    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        if self.hit(x, y) == Some(Part::Icon) {
            return Some(vec![Effect::Close]);
        }
        None
    }

    fn button(&mut self, button: crate::kit::Button, down: bool, x: i32, y: i32) -> Vec<Effect<Part>> {
        if button == crate::kit::Button::Right
            && !down
            && crate::kit::TITLE_ROWS.contains(&y)
            && matches!(self.hit(x, y), None | Some(Part::Icon))
        {
            return vec![Effect::Activate(Part::TitleMenu)];
        }
        Vec::new()
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
        if !active {
            self.menus.leave();
        }
    }
    fn pointer_left(&mut self) -> bool {
        self.menus.pointer_left()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(seed: u64) -> HeartsWindow {
        HeartsWindow::new(
            Era::Win98,
            ["Player".into(), "Pauline".into(), "Michele".into(), "Ben".into()],
            Speed::Fast,
            true,
            seed,
        )
    }

    #[test]
    fn a_deal_waits_for_three_cards_to_pass_left() {
        let mut w = window(3);
        assert_eq!(w.phase, Phase::Passing);
        assert_eq!(w.status(), "Select three cards to pass to Pauline.");
        assert!(w.passing[1..].iter().all(|p| p.len() == 3), "the computer players' dots");
        assert!(!w.enabled(Part::Button));
        for i in [12, 11, 10, 9] {
            let (x, y) = card_place(HUMAN, i, false);
            w.click_table(x + 2, y + 50);
        }
        assert_eq!(w.raised.iter().filter(|&&r| r).count(), 3, "no more than three");
        assert!(w.enabled(Part::Button));
        w.press_button();
        assert_eq!(w.phase, Phase::Accept);
        assert_eq!(w.status(), "Press OK to accept cards.");
        assert_eq!(w.raised.iter().filter(|&&r| r).count(), 3, "the received cards stand raised");
        w.press_button();
        assert_eq!(w.phase, Phase::Playing);
    }

    #[test]
    fn hands_and_a_whole_game_play_to_the_end_with_the_timers() {
        let mut w = window(11);
        let mut ms = 0u64;
        let mut hands = 0;
        while !w.game_over() {
            w.pass_rightmost();
            w.play_first_legal();
            w.tick(15);
            ms += 15;
            for e in w.take_events() {
                if e == Event::HandOver {
                    hands += 1;
                    assert_eq!(w.status(), "Score");
                    let totals = w.totals();
                    assert!(totals.iter().sum::<i32>() % 26 == 0);
                    assert_eq!(w.owed, Owed::Sheet);
                    w.sheet_closed();
                }
            }
            assert!(ms < 60 * 60 * 1000, "the game ends");
        }
        assert!(hands >= 2);
        assert!(w.totals().iter().any(|&t| t >= 100));
        assert!(w.menu_states().new_game, "New Game once the game is over");
        assert_eq!(w.owed, Owed::PlayAgain, "the sheet closed at the end: the question");
        w.play_again(false);
        assert_eq!((w.owed, w.game_over()), (Owed::Nothing, true), "No leaves the finished game");
        w.new_game();
        assert_eq!(w.totals(), [0; 4]);
    }

    /// Plays on (the person's first legal cards) until the hand is over.
    fn to_hand_end(w: &mut HeartsWindow) {
        for _ in 0..200_000 {
            w.pass_rightmost();
            w.play_first_legal();
            w.tick(15);
            if matches!(w.phase, Phase::HandOver | Phase::GameOver) {
                return;
            }
        }
        panic!("the hand ends");
    }

    /// F1 of the review of 2026-12-05: the next hand follows from the game's state. A sheet closed
    /// by a change of the bar's look (no OK) is owed again and shown again; a sheet that replaced
    /// it (Score... after Options during the last trick) leads on when the person closes it.
    #[test]
    fn the_next_hand_follows_from_the_game_not_from_one_window() {
        let mut w = window(4);
        assert_eq!(w.to_show(false, false), None, "nothing owed while playing");
        to_hand_end(&mut w);
        assert_eq!(w.phase, Phase::HandOver);
        assert_eq!(w.take_events().last(), Some(&Event::HandOver));
        // The sheet is up: nothing more to show.
        assert_eq!(w.to_show(true, false), None);
        // A change of look closed it without its OK: it is shown again, nothing is dealt.
        assert_eq!(w.to_show(false, false), Some(Owed::Sheet));
        assert_eq!(w.phase, Phase::HandOver);
        // Options or About still open: the sheet waits for it.
        assert_eq!(w.to_show(false, true), None);
        // Whichever sheet the person closes, the next hand is dealt, once.
        let hand = w.hand_no;
        w.sheet_closed();
        assert_eq!((w.phase, w.hand_no, w.owed), (Phase::Passing, hand + 1, Owed::Nothing));
        w.sheet_closed();
        assert_eq!(w.hand_no, hand + 1, "Score... during play deals nothing");
        assert_eq!(w.to_show(false, false), None);
    }

    /// F4 of the review of 2026-12-05: while a full trick waits and is taken away the status line
    /// keeps naming its last player (as the 98 Reference PC does), then names the winner.
    #[test]
    fn the_status_line_keeps_the_last_player_until_the_trick_is_gone() {
        let mut w = window(6);
        w.pass_rightmost();
        for _ in 0..10_000 {
            w.play_first_legal();
            w.tick(5);
            if matches!(w.phase, Phase::Shown { .. }) {
                break;
            }
        }
        assert!(matches!(w.phase, Phase::Shown { .. }));
        let names = w.names.clone();
        let line = |seat: usize| {
            if seat == HUMAN { "Select a card to play.".to_string() } else { format!("Waiting for {} to move...", names[seat]) }
        };
        let last = (w.trick.leader + 3) % PLAYERS;
        let winner = w.trick.winner().unwrap();
        assert_eq!(w.status(), line(last));
        while !matches!(w.phase, Phase::Collecting { .. }) {
            w.tick(15);
        }
        assert_eq!(w.status(), line(last), "while the cards are taken away");
        while matches!(w.phase, Phase::Collecting { .. }) {
            w.tick(15);
        }
        assert_eq!(w.phase, Phase::Playing);
        assert_eq!(w.trick.leader, winner);
        assert_eq!(w.status(), line(winner));
    }

    /// F11 of the review of 2026-12-05: the 16-pixel title icon (98's shrunk title-bar picture,
    /// with colours outside the 16) is converted by the 16-colour rules in 16 and 256 colours: the
    /// frame draws it through `colors16::draw_picture`, as every program's icon.
    #[test]
    fn the_title_icon_keeps_to_the_16_colours_in_16_and_256_colours() {
        let regular = crate::text::stored("MS Sans Serif", 11, false).unwrap();
        let bold = crate::text::stored("MS Sans Serif", 11, true).unwrap();
        let fonts = Fonts { regular: &regular, bold: &bold };
        let icon = Rect::new(window::FRAME + 2, window::FRAME + 1, 16, 16);
        let outside = |fb: &Framebuffer| {
            (icon.y..icon.bottom())
                .flat_map(|y| (icon.x..icon.right()).map(move |x| (x, y)))
                .filter(|&(x, y)| colors16::index(fb.get(x, y)).is_none())
                .count()
        };
        for era in [Era::Win95, Era::Win98] {
            let mut w = window(3);
            w.set_era(era);
            let true_color = crate::theme::theme_in(era, crate::theme::Depth::TrueColor);
            let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0xFF00_0000);
            w.paint(&mut fb, true_color, &fonts);
            assert!(outside(&fb) > 0, "98's picture has colours outside the 16");
            for depth in [crate::theme::Depth::Sixteen, crate::theme::Depth::TwoFiftySix] {
                let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0xFF00_0000);
                w.paint(&mut fb, crate::theme::theme_in(era, depth), &fonts);
                assert_eq!(outside(&fb), 0, "{era:?} {depth:?}");
            }
        }
    }

    /// F3 of the review of 2026-12-05: a long name stays on its side of the table, never over
    /// the frame, the right-hand one ending where "Ben" ends.
    #[test]
    fn long_names_stay_on_their_side_of_the_table() {
        let fonts_regular = crate::text::stored("MS Sans Serif", 11, false).unwrap();
        let fonts_bold = crate::text::stored("MS Sans Serif", 11, true).unwrap();
        let fonts = Fonts { regular: &fonts_regular, bold: &fonts_bold };
        let theme = crate::theme::theme_in(Era::Win98, crate::theme::Depth::TrueColor);
        let long = "WWWWWWWWWWWWWWW".to_string();
        let paint = |names: [String; 4]| {
            let mut w = window(3);
            w.names = names;
            let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0xFF00_0000);
            w.paint(&mut fb, theme, &fonts);
            fb
        };
        let black_in = |fb: &Framebuffer, r: Rect| {
            (r.x..r.right()).filter(|&x| (r.y..r.bottom()).any(|y| fb.get(x, y) & 0xFF_FFFF == 0)).collect::<Vec<_>>()
        };
        let plain = paint(["Player".into(), "Pauline".into(), "Michele".into(), "Ben".into()]);
        let long = paint([long.clone(), long.clone(), long.clone(), long]);
        // Ben's row: right of the person's hand, below Ben's cards.
        let row = Rect::new(396, 385, TABLE.right() - 396, 12);
        let (ben, wide) = (black_in(&plain, row), black_in(&long, row));
        // (98's "Ben" ends at 524, the long name at 525: a W's ink reaches one pixel further.)
        let end = *ben.last().unwrap();
        assert!(wide.first() == Some(&396) && (end..=end + 1).contains(wide.last().unwrap()), "{:?}", (wide.first(), wide.last(), end));
        // The frame's right edge (x 537 on) is untouched by the long name.
        for x in TABLE.right()..SIZE.0 {
            for y in 383..400 {
                assert_eq!(long.get(x, y), plain.get(x, y), "frame at ({x}, {y})");
            }
        }
        // Michele's: cut at the table's right edge; Pauline's: before the top hand (the Reference
        // PC's: 398 to 536, 14 to 143).
        let top = black_in(&long, Rect::new(396, 46, TABLE.right() - 396, 11));
        assert_eq!((top.first(), top.last()), (Some(&398), Some(&536)));
        let left = black_in(&long, Rect::new(0, 93, 144, 11));
        assert_eq!((left.first(), left.last()), (Some(&14), Some(&143)));
        // The person's: ends where "Player" ends, cut at the table's left edge.
        let person = black_in(&long, Rect::new(0, 433, 144, 11));
        assert_eq!(person.first(), Some(&3));
        assert_eq!(person.last(), black_in(&plain, Rect::new(0, 433, 144, 11)).last());
    }

    #[test]
    fn a_trick_stays_two_seconds_before_it_is_taken() {
        let mut w = window(5);
        w.pass_rightmost();
        // Play until a trick is full.
        for _ in 0..10_000 {
            w.play_first_legal();
            w.tick(5);
            if matches!(w.phase, Phase::Shown { .. }) {
                break;
            }
        }
        let Phase::Shown { until } = w.phase else { panic!("a full trick") };
        assert_eq!(until - w.now, TRICK_PAUSE.min(until - w.now));
        w.tick(TRICK_PAUSE - 10);
        assert!(matches!(w.phase, Phase::Shown { .. }));
        w.tick(20);
        assert!(matches!(w.phase, Phase::Collecting { .. }));
    }

    #[test]
    fn an_illegal_card_is_refused_in_the_games_words() {
        let mut w = window(9);
        w.pass_rightmost();
        for _ in 0..1000 {
            if w.whose_turn() == Some(HUMAN) {
                break;
            }
            w.tick(10);
        }
        assert_eq!(w.whose_turn(), Some(HUMAN));
        let hand = w.hand(HUMAN);
        let legal = game::legal(&hand, &w.trick, w.first, w.broken);
        if let Some(i) = (0..HAND).find(|&i| w.slots[HUMAN][i].is_some_and(|c| !legal.contains(&c))) {
            let (x, y) = card_place(HUMAN, i, false);
            let right =
                (i + 1..HAND).find(|&j| w.slots[HUMAN][j].is_some()).map_or(art::WIDTH, |j| PITCH * (j - i) as i32);
            w.click_table(x + right.min(art::WIDTH) - 2, y + 50);
            assert!(w.refusal.is_some());
            assert_eq!(w.status(), w.refusal.clone().unwrap());
        }
    }
}
