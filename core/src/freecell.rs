//! FreeCell rules, as pure logic with no painting and no window: the board (four free
//! cells, four foundations, eight cascades), the numbered deals, legal moves including
//! supermoves, undo, safe automatic foundation moves, the clock and the statistics the
//! program remembers between runs. A future form paints from the accessors here and
//! feeds clicks back as [`Move`]s; nothing in this module knows about eras or pixels.
//!
//! The numbered deals reproduce the behaviour of the classic Microsoft game (the one
//! shipped from Windows 95 to Windows 7): deal numbers 1 to 32,000, each number seeding
//! the same linear congruential generator the Microsoft C runtime used, cards drawn
//! from a rank-major deck by tail overwrite and dealt left to right across the eight
//! cascades. This is a reimplementation of that documented behaviour, written from the
//! algorithm's description; no Microsoft code or assets are used. Deal 1 and deal 617
//! are pinned card for card in the tests against their published layouts.
//!
//! Two rules choices worth knowing before painting a form on top of this:
//!
//! - Each foundation slot belongs to one suit, in [`Suit::ALL`] order (clubs, diamonds,
//!   hearts, spades), so a form may paint the suit on the empty slot and an ace only
//!   ever lands in its own slot. Double-click and automatic moves find the slot
//!   themselves through [`Game::move_to_foundation`] and [`Game::auto_move_safe`].
//! - A card on a foundation is home: it cannot be moved back out. That is why the
//!   automatic move is only the *safe* one (see [`Game::is_safe_foundation`]); moving a
//!   card home early by hand is always allowed and is the player's own risk.

use crate::solitaire::game::{Card, Suit};

/// Free cells across the top left of the board.
pub const FREE_CELLS: usize = 4;
/// Foundation piles across the top right, one per suit.
pub const FOUNDATIONS: usize = 4;
/// Cascades (columns) the deal is spread over.
pub const CASCADES: usize = 8;
/// The classic numbered deals run from 1 to this number.
pub const MAX_NUMBERED_DEAL: u32 = 32_000;
/// The one deal in 1..=32,000 that cannot be won. It can still be selected by number,
/// as in the original, but a random game never deals it.
pub const UNWINNABLE_DEAL: u32 = 11_982;

/// One place cards can sit. Indexes are 0-based, left to right as painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pile {
    FreeCell(usize),
    Foundation(usize),
    Cascade(usize),
}

impl Pile {
    /// Every pile on the board, free cells first, then foundations, then cascades:
    /// the order a form paints them in.
    pub const ALL: [Self; FREE_CELLS + FOUNDATIONS + CASCADES] = [
        Self::FreeCell(0),
        Self::FreeCell(1),
        Self::FreeCell(2),
        Self::FreeCell(3),
        Self::Foundation(0),
        Self::Foundation(1),
        Self::Foundation(2),
        Self::Foundation(3),
        Self::Cascade(0),
        Self::Cascade(1),
        Self::Cascade(2),
        Self::Cascade(3),
        Self::Cascade(4),
        Self::Cascade(5),
        Self::Cascade(6),
        Self::Cascade(7),
    ];

    /// Whether the index names a pile that exists.
    pub fn is_valid(self) -> bool {
        match self {
            Self::FreeCell(index) => index < FREE_CELLS,
            Self::Foundation(index) => index < FOUNDATIONS,
            Self::Cascade(index) => index < CASCADES,
        }
    }
}

/// Taking `count` cards from the exposed end of `from` and putting them on `to`.
/// `count` is 1 except for a sequence lifted from a cascade; a sequence only moves
/// when the free cells and empty cascades could have shuffled it across one card at
/// a time (the supermove capacity, [`Game::max_supermove`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: Pile,
    pub to: Pile,
    pub count: usize,
}

impl Move {
    pub fn new(from: Pile, to: Pile, count: usize) -> Self {
        Self { from, to, count }
    }

    /// A single card, the only kind a free cell or a foundation ever takes.
    pub fn single(from: Pile, to: Pile) -> Self {
        Self::new(from, to, 1)
    }
}

/// The board at one moment. Kept whole so undo is a stack of these.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Position {
    free: [Option<Card>; FREE_CELLS],
    foundations: [Vec<Card>; FOUNDATIONS],
    /// Each cascade from its head (first dealt) to its exposed end.
    cascades: [Vec<Card>; CASCADES],
    moves: u32,
}

impl Position {
    fn empty() -> Self {
        Self { free: [None; FREE_CELLS], foundations: Default::default(), cascades: Default::default(), moves: 0 }
    }
}

/// One game of FreeCell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    position: Position,
    /// Every earlier position, oldest first. Undo pops; there is no redo, and a new
    /// move after undoing simply continues from the position undo left behind.
    history: Vec<Position>,
    deal_number: Option<u32>,
    /// The clock runs from the first successful move until the game is won.
    started: bool,
    seconds: u32,
}

/// The deck before dealing: ace of clubs, ace of diamonds, ace of hearts, ace of
/// spades, two of clubs, and so on up to the king of spades.
fn ordered_deck() -> [Card; 52] {
    std::array::from_fn(|i| Card { suit: Suit::ALL[i % 4], rank: (i / 4 + 1) as u8 })
}

/// The cards of a numbered deal, in dealing order (the first card dealt heads the
/// first cascade, the ninth card sits on it, and so on).
///
/// The generator is the Microsoft C runtime's: the state advances by
/// `state = state * 214013 + 2531011` and each roll is bits 16..31 of the new state.
/// Each roll picks a card from those still in the deck by index modulo the number
/// remaining, and the last remaining card fills the gap the picked card left (tail
/// overwrite) rather than the deck closing up. That detail is what makes the numbers
/// come out the same as the original game's.
fn dealt_cards(number: u32) -> [Card; 52] {
    let mut state = number;
    let mut deck = ordered_deck();
    let mut remaining = deck.len();
    let mut dealt = [deck[0]; 52];
    for slot in &mut dealt {
        state = state.wrapping_mul(214013).wrapping_add(2531011);
        let roll = (state >> 16) & 0x7fff;
        let picked = roll as usize % remaining;
        *slot = deck[picked];
        remaining -= 1;
        deck[picked] = deck[remaining];
    }
    dealt
}

impl Game {
    /// A numbered deal, 1 to [`MAX_NUMBERED_DEAL`]. The first four cascades get seven
    /// cards and the last four six, all face up; free cells and foundations start empty.
    pub fn numbered(number: u32) -> Option<Self> {
        if !(1..=MAX_NUMBERED_DEAL).contains(&number) {
            return None;
        }
        let mut position = Position::empty();
        for (index, card) in dealt_cards(number).into_iter().enumerate() {
            position.cascades[index % CASCADES].push(card);
        }
        Some(Self { position, history: Vec::new(), deal_number: Some(number), started: false, seconds: 0 })
    }

    /// A random game from a seed the caller supplies (a clock, say). The same seed
    /// always deals the same game, which keeps tests and replays honest. Like the
    /// original's random game this picks one of the numbered deals, so the number can
    /// be shown and selected again later; it never picks [`UNWINNABLE_DEAL`].
    pub fn random(seed: u64) -> Self {
        // A splitmix64 scramble, so nearby seeds (two clock readings a second apart)
        // land on unrelated deal numbers instead of neighbouring ones.
        let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        let mut number = (z % u64::from(MAX_NUMBERED_DEAL - 1)) as u32 + 1;
        if number >= UNWINNABLE_DEAL {
            number += 1;
        }
        Self::numbered(number).expect("the number is inside the numbered range by construction")
    }

    /// Rebuilds a game from a saved or constructed position. The position must hold
    /// the whole deck exactly once, and each foundation must be its own suit climbing
    /// from the ace; anything else is refused rather than repaired. Cascades and free
    /// cells may hold their cards in any order, as they do mid-game.
    pub fn from_position(
        free: [Option<Card>; FREE_CELLS],
        foundations: [Vec<Card>; FOUNDATIONS],
        cascades: [Vec<Card>; CASCADES],
    ) -> Option<Self> {
        let mut seen = [false; 52];
        let mut check = |card: Card| -> bool {
            if !(1..=13).contains(&card.rank) {
                return false;
            }
            let index = (card.rank as usize - 1) * 4 + card.suit as usize;
            !std::mem::replace(&mut seen[index], true)
        };
        for card in free.into_iter().flatten() {
            if !check(card) {
                return None;
            }
        }
        for (slot, pile) in foundations.iter().enumerate() {
            for (height, card) in pile.iter().enumerate() {
                if card.suit != Suit::ALL[slot] || card.rank as usize != height + 1 || !check(*card) {
                    return None;
                }
            }
        }
        for card in cascades.iter().flatten() {
            if !check(*card) {
                return None;
            }
        }
        if seen.iter().any(|present| !present) {
            return None;
        }
        Some(Self {
            position: Position { free, foundations, cascades, moves: 0 },
            history: Vec::new(),
            deal_number: None,
            started: false,
            seconds: 0,
        })
    }

    /// The number this game was dealt as, if it has one.
    pub fn deal_number(&self) -> Option<u32> {
        self.deal_number
    }

    /// Records the deal number of a position rebuilt with [`Game::from_position`], so
    /// a restored game can still show (and be replayed as) its number. Refuses numbers
    /// outside the numbered range.
    pub fn set_deal_number(&mut self, number: Option<u32>) -> bool {
        if number.is_some_and(|n| !(1..=MAX_NUMBERED_DEAL).contains(&n)) {
            return false;
        }
        self.deal_number = number;
        true
    }

    pub fn free_cells(&self) -> &[Option<Card>; FREE_CELLS] {
        &self.position.free
    }

    /// Foundation piles in [`Suit::ALL`] order; each climbs from the ace of its suit.
    pub fn foundations(&self) -> &[Vec<Card>; FOUNDATIONS] {
        &self.position.foundations
    }

    /// Cascades from head to exposed end, all face up.
    pub fn cascades(&self) -> &[Vec<Card>; CASCADES] {
        &self.position.cascades
    }

    /// The cards on a pile, head first and exposed card last; empty for an empty pile
    /// and for an index that names no pile.
    pub fn pile_cards(&self, pile: Pile) -> &[Card] {
        match pile {
            Pile::FreeCell(index) => self.position.free.get(index).map_or(&[], Option::as_slice),
            Pile::Foundation(index) => self.position.foundations.get(index).map_or(&[], Vec::as_slice),
            Pile::Cascade(index) => self.position.cascades.get(index).map_or(&[], Vec::as_slice),
        }
    }

    /// The exposed card of a pile, the one a click or a drag starts from.
    pub fn top(&self, pile: Pile) -> Option<Card> {
        self.pile_cards(pile).last().copied()
    }

    /// Which suit a foundation slot belongs to.
    pub fn foundation_suit(slot: usize) -> Option<Suit> {
        Suit::ALL.get(slot).copied()
    }

    /// Which foundation slot a suit belongs in.
    pub fn foundation_for(suit: Suit) -> usize {
        suit as usize
    }

    /// Successful moves made, counting each automatic foundation card as its own move.
    /// Undoing takes the count back with the position.
    pub fn moves(&self) -> u32 {
        self.position.moves
    }

    /// Cards already home on the foundations.
    pub fn home_count(&self) -> usize {
        self.position.foundations.iter().map(Vec::len).sum()
    }

    /// Cards not yet home: the counter the original shows beside the board.
    pub fn cards_remaining(&self) -> usize {
        52 - self.home_count()
    }

    pub fn won(&self) -> bool {
        self.position.foundations.iter().all(|pile| pile.len() == 13)
    }

    pub fn empty_free_cells(&self) -> usize {
        self.position.free.iter().filter(|cell| cell.is_none()).count()
    }

    pub fn empty_cascades(&self) -> usize {
        self.position.cascades.iter().filter(|cascade| cascade.is_empty()).count()
    }

    /// Whether the clock is running: it starts on the first successful move.
    pub fn started(&self) -> bool {
        self.started
    }

    pub fn seconds(&self) -> u32 {
        self.seconds
    }

    /// Advances the clock, returning whether it changed. The clock does not run before
    /// the first move or after the game is won, and undoing never winds it back.
    pub fn advance_time(&mut self, delta_seconds: u32) -> bool {
        if !self.started || self.won() {
            return false;
        }
        let seconds = self.seconds.saturating_add(delta_seconds);
        if seconds == self.seconds {
            return false;
        }
        self.seconds = seconds;
        true
    }

    /// The longest sequence that could be shuffled across right now, one card at a
    /// time through the free cells and empty cascades: `(1 + free cells) * 2^(empty
    /// cascades)`. A sequence landing in an empty cascade cannot also use that cascade
    /// as a buffer, so the destination costs one empty cascade of capacity.
    pub fn max_supermove(&self, to_empty_cascade: bool) -> usize {
        let buffers = self.empty_cascades().saturating_sub(usize::from(to_empty_cascade));
        (1 + self.empty_free_cells()) << buffers
    }

    /// How many cards a valid sequence starting at `index` in a cascade runs to: the
    /// length of the exposed suffix from `index` when it descends in alternating
    /// colours all the way to the end, and 0 when it does not (or the index names no
    /// card). A form uses this to decide what a drag may lift; whether the lifted
    /// sequence may land somewhere is [`Game::can_move`]'s question, because capacity
    /// depends on the destination.
    pub fn sequence_len(&self, cascade: usize, index: usize) -> usize {
        let Some(cards) = self.position.cascades.get(cascade) else { return 0 };
        let Some(suffix) = cards.get(index..) else { return 0 };
        if suffix.is_empty() || !suffix.windows(2).all(|pair| fits(pair[1], pair[0])) {
            return 0;
        }
        suffix.len()
    }

    /// Whether a move is legal right now. Purely the rules: relocating a whole
    /// cascade into an empty cascade is legal here even though it changes nothing
    /// ([`Game::legal_moves`] leaves such no-ops out of its list).
    pub fn can_move(&self, mv: Move) -> bool {
        if mv.count == 0 || !mv.from.is_valid() || !mv.to.is_valid() || mv.from == mv.to {
            return false;
        }
        // The cards being lifted, head of the sequence first.
        let lifted: &[Card] = match mv.from {
            // A card on a foundation is home and never moves again.
            Pile::Foundation(_) => return false,
            Pile::FreeCell(index) => {
                if mv.count != 1 {
                    return false;
                }
                self.pile_cards(Pile::FreeCell(index))
            }
            Pile::Cascade(index) => {
                let cards = &self.position.cascades[index];
                if mv.count > cards.len() || self.sequence_len(index, cards.len() - mv.count) != mv.count {
                    return false;
                }
                &cards[cards.len() - mv.count..]
            }
        };
        let Some(&card) = lifted.first() else { return false };
        match mv.to {
            Pile::FreeCell(index) => mv.count == 1 && self.position.free[index].is_none(),
            Pile::Foundation(index) => {
                mv.count == 1
                    && card.suit == Suit::ALL[index]
                    && card.rank as usize == self.position.foundations[index].len() + 1
            }
            Pile::Cascade(index) => {
                if mv.from == Pile::Cascade(index) {
                    return false;
                }
                let destination = &self.position.cascades[index];
                if mv.count > self.max_supermove(destination.is_empty()) {
                    return false;
                }
                destination.last().is_none_or(|&top| fits(card, top))
            }
        }
    }

    /// Every move worth offering right now, for hints and for telling whether the game
    /// is stuck. Destinations that are interchangeable appear once (the first empty
    /// free cell, the first empty cascade), and relocating a whole cascade into an
    /// empty cascade is left out because it changes nothing.
    pub fn legal_moves(&self) -> Vec<Move> {
        let first_empty_free = self.position.free.iter().position(Option::is_none);
        let first_empty_cascade = self.position.cascades.iter().position(Vec::is_empty);
        let mut moves = Vec::new();
        let mut offer = |game: &Self, mv: Move| {
            if game.can_move(mv) {
                moves.push(mv);
            }
        };
        // Sources: each occupied free cell, and every sequence suffix of each cascade.
        let mut sources: Vec<(Pile, usize)> = Vec::new();
        for index in 0..FREE_CELLS {
            if self.position.free[index].is_some() {
                sources.push((Pile::FreeCell(index), 1));
            }
        }
        for (index, cascade) in self.position.cascades.iter().enumerate() {
            for start in 0..cascade.len() {
                if self.sequence_len(index, start) > 0 {
                    sources.push((Pile::Cascade(index), cascade.len() - start));
                }
            }
        }
        for (from, count) in sources {
            if count == 1 {
                if let Some(card) = self.top(from) {
                    offer(self, Move::single(from, Pile::Foundation(Self::foundation_for(card.suit))));
                }
                if !matches!(from, Pile::FreeCell(_))
                    && let Some(cell) = first_empty_free
                {
                    offer(self, Move::single(from, Pile::FreeCell(cell)));
                }
            }
            for index in 0..CASCADES {
                if from == Pile::Cascade(index) {
                    continue;
                }
                if self.position.cascades[index].is_empty() {
                    // One empty destination is enough, and moving a whole cascade
                    // into it is a no-op rather than a move.
                    let whole_cascade = matches!(from, Pile::Cascade(source)
                        if count == self.position.cascades[source].len());
                    if Some(index) != first_empty_cascade || whole_cascade {
                        continue;
                    }
                }
                offer(self, Move::new(from, Pile::Cascade(index), count));
            }
        }
        moves
    }

    /// Whether no move worth making remains. A won game is not stuck.
    pub fn is_stuck(&self) -> bool {
        !self.won() && self.legal_moves().is_empty()
    }

    /// Makes a move if it is legal, recording the position for undo. Returns whether
    /// the move happened; an illegal move changes nothing, clock included.
    pub fn apply(&mut self, mv: Move) -> bool {
        if !self.can_move(mv) {
            return false;
        }
        self.history.push(self.position.clone());
        let position = &mut self.position;
        let cards: Vec<Card> = match mv.from {
            Pile::FreeCell(index) => vec![position.free[index].take().expect("can_move checked the cell")],
            Pile::Cascade(index) => {
                let cascade = &mut position.cascades[index];
                cascade.split_off(cascade.len() - mv.count)
            }
            Pile::Foundation(_) => unreachable!("can_move refuses foundation sources"),
        };
        match mv.to {
            Pile::FreeCell(index) => position.free[index] = Some(cards[0]),
            Pile::Foundation(index) => position.foundations[index].extend(cards),
            Pile::Cascade(index) => position.cascades[index].extend(cards),
        }
        position.moves = position.moves.saturating_add(1);
        self.started = true;
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    /// How many moves can be taken back.
    pub fn undo_depth(&self) -> usize {
        self.history.len()
    }

    /// Takes back the last move, move counter included. The clock keeps running.
    /// Undoing is allowed even after the winning move; a form that records statistics
    /// on the win should record them once, not once per arrival at the win.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.history.pop() else { return false };
        self.position = previous;
        true
    }

    /// Sends the exposed card of a pile home if its foundation is ready for it: the
    /// double-click move. This is the player's choice, safe or not.
    pub fn move_to_foundation(&mut self, from: Pile) -> bool {
        let Some(card) = self.top(from) else { return false };
        self.apply(Move::single(from, Pile::Foundation(Self::foundation_for(card.suit))))
    }

    /// Whether sending this card home could never hurt: its foundation is ready for
    /// it, and no card still in play needs it as a landing place. A card is only ever
    /// landed on by the opposite colour one rank below, so once both opposite-colour
    /// foundations have climbed to that rank (always true for aces and twos), the card
    /// has no work left on the board.
    pub fn is_safe_foundation(&self, card: Card) -> bool {
        if card.rank as usize != self.position.foundations[Self::foundation_for(card.suit)].len() + 1 {
            return false;
        }
        if card.rank <= 2 {
            return true;
        }
        Suit::ALL
            .into_iter()
            .filter(|suit| suit.red() != card.suit.red())
            .all(|suit| self.position.foundations[Self::foundation_for(suit)].len() + 1 >= card.rank as usize)
    }

    /// The safe automatic foundation moves available right now, one per exposed card
    /// that qualifies, free cells first. A form animating the automatic move can take
    /// these one at a time; [`Game::auto_move_safe`] applies the whole cascade of them.
    pub fn safe_auto_moves(&self) -> Vec<Move> {
        let mut moves = Vec::new();
        for index in 0..FREE_CELLS {
            if let Some(card) = self.position.free[index]
                && self.is_safe_foundation(card)
            {
                moves.push(Move::single(Pile::FreeCell(index), Pile::Foundation(Self::foundation_for(card.suit))));
            }
        }
        for index in 0..CASCADES {
            if let Some(card) = self.top(Pile::Cascade(index))
                && self.is_safe_foundation(card)
            {
                moves.push(Move::single(Pile::Cascade(index), Pile::Foundation(Self::foundation_for(card.suit))));
            }
        }
        moves
    }

    /// Sends every safely-homeward card to its foundation, repeating as each card home
    /// makes the next one safe, and returns how many cards moved. Each card is its own
    /// move for the counter and for undo, as in the original.
    pub fn auto_move_safe(&mut self) -> usize {
        let mut moved = 0;
        while let Some(&mv) = self.safe_auto_moves().first() {
            if !self.apply(mv) {
                break;
            }
            moved += 1;
        }
        moved
    }
}

/// Whether `card` may be laid on `top` in a cascade: one rank below, opposite colour.
fn fits(card: Card, top: Card) -> bool {
    top.rank.checked_sub(1) == Some(card.rank) && card.suit.red() != top.suit.red()
}

/// What the program remembers between runs, as plain data the caller supplies results
/// to and persists: games played and won, the best winning time, and the streaks the
/// original's statistics dialog shows. Serialised as tolerant `key = value` text in
/// the same spirit as the other games' settings files; reading never fails, and what
/// cannot be understood is left at its default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    pub played: u32,
    pub won: u32,
    /// The fastest win, in seconds; `None` until a game is won.
    pub best_seconds: Option<u32>,
    /// The running streak: positive for consecutive wins, negative for losses.
    pub current_streak: i32,
    /// The longest winning streak.
    pub best_streak: u32,
}

impl Statistics {
    /// Records a win that took `seconds`. Only a faster time replaces the best.
    pub fn record_win(&mut self, seconds: u32) {
        self.played = self.played.saturating_add(1);
        self.won = self.won.saturating_add(1);
        if self.best_seconds.is_none_or(|best| seconds < best) {
            self.best_seconds = Some(seconds);
        }
        self.current_streak = if self.current_streak > 0 { self.current_streak.saturating_add(1) } else { 1 };
        self.best_streak = self.best_streak.max(self.current_streak as u32);
    }

    /// Records a loss (a game given up or abandoned for a new deal).
    pub fn record_loss(&mut self) {
        self.played = self.played.saturating_add(1);
        self.current_streak = if self.current_streak < 0 { self.current_streak.saturating_sub(1) } else { -1 };
    }

    /// Wins as a whole percentage of games played; `None` before any game.
    pub fn win_percentage(&self) -> Option<u32> {
        (self.played > 0).then(|| (u64::from(self.won) * 100 / u64::from(self.played)) as u32)
    }

    /// Forgets everything, as the statistics dialog's reset does.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        let mut out = String::from("# FreeCell statistics.\r\n");
        out.push_str(&format!("played = {}\r\n", self.played));
        out.push_str(&format!("won = {}\r\n", self.won));
        if let Some(seconds) = self.best_seconds {
            out.push_str(&format!("best_seconds = {seconds}\r\n"));
        }
        out.push_str(&format!("current_streak = {}\r\n", self.current_streak));
        out.push_str(&format!("best_streak = {}\r\n", self.best_streak));
        out
    }

    /// Reads the file's text. Unknown or malformed lines are ignored, and a record
    /// claiming more wins than games is brought back inside what is possible.
    pub fn parse(text: &str) -> Self {
        let mut stats = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            match key {
                "played" => stats.played = value.parse().unwrap_or(stats.played),
                "won" => stats.won = value.parse().unwrap_or(stats.won),
                "best_seconds" => stats.best_seconds = value.parse().ok().or(stats.best_seconds),
                "current_streak" => stats.current_streak = value.parse().unwrap_or(stats.current_streak),
                "best_streak" => stats.best_streak = value.parse().unwrap_or(stats.best_streak),
                _ => {}
            }
        }
        stats.won = stats.won.min(stats.played);
        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Suit::*;

    fn card(suit: Suit, rank: u8) -> Card {
        Card { suit, rank }
    }

    /// A board with nothing on it, for building positions card by card. The deck is
    /// not whole here, which the move rules do not care about.
    fn blank() -> Game {
        let mut game = Game::numbered(1).unwrap();
        game.position = Position::empty();
        game.deal_number = None;
        game
    }

    fn cascade(index: usize) -> Pile {
        Pile::Cascade(index)
    }

    #[test]
    fn deal_one_matches_the_published_layout() {
        let game = Game::numbered(1).unwrap();
        // The published layout of deal 1, cascade by cascade, head first.
        let expected: [&[(Suit, u8)]; CASCADES] = [
            &[(Diamonds, 11), (Diamonds, 13), (Spades, 2), (Clubs, 4), (Spades, 3), (Diamonds, 6), (Spades, 6)],
            &[(Diamonds, 2), (Clubs, 13), (Spades, 13), (Clubs, 5), (Diamonds, 10), (Spades, 8), (Clubs, 9)],
            &[(Hearts, 9), (Spades, 9), (Diamonds, 9), (Spades, 10), (Spades, 4), (Diamonds, 8), (Hearts, 2)],
            &[(Clubs, 11), (Spades, 5), (Diamonds, 12), (Hearts, 12), (Hearts, 10), (Spades, 12), (Hearts, 6)],
            &[(Diamonds, 5), (Diamonds, 1), (Spades, 11), (Hearts, 4), (Hearts, 8), (Clubs, 6)],
            &[(Hearts, 7), (Clubs, 12), (Spades, 1), (Clubs, 1), (Clubs, 2), (Diamonds, 3)],
            &[(Clubs, 7), (Hearts, 13), (Hearts, 1), (Diamonds, 4), (Hearts, 11), (Clubs, 8)],
            &[(Hearts, 5), (Hearts, 3), (Clubs, 3), (Spades, 7), (Diamonds, 7), (Clubs, 10)],
        ];
        for (column, want) in game.cascades().iter().zip(expected) {
            let want: Vec<Card> = want.iter().map(|&(suit, rank)| card(suit, rank)).collect();
            assert_eq!(*column, want);
        }
        assert_eq!(game.deal_number(), Some(1));
        assert_eq!(game.moves(), 0);
        assert_eq!(game.cards_remaining(), 52);
        assert!(!game.won() && !game.started() && !game.can_undo());
    }

    #[test]
    fn every_numbered_deal_is_a_whole_deck_in_seven_seven_seven_seven_six_six_six_six() {
        for number in [1, 2, 617, UNWINNABLE_DEAL, 31_999, MAX_NUMBERED_DEAL] {
            let game = Game::numbered(number).unwrap();
            let sizes: Vec<usize> = game.cascades().iter().map(Vec::len).collect();
            assert_eq!(sizes, [7, 7, 7, 7, 6, 6, 6, 6], "deal {number}");
            assert!(game.free_cells().iter().all(Option::is_none));
            assert!(game.foundations().iter().all(Vec::is_empty));
            let mut seen = [false; 52];
            for card in game.cascades().iter().flatten() {
                let index = (card.rank as usize - 1) * 4 + card.suit as usize;
                assert!(!std::mem::replace(&mut seen[index], true), "deal {number} repeats {card:?}");
            }
            assert!(seen.iter().all(|present| *present), "deal {number} is missing a card");
            // The same number deals the same game, every time.
            assert_eq!(Game::numbered(number).unwrap(), game);
        }
        assert!(Game::numbered(0).is_none());
        assert!(Game::numbered(MAX_NUMBERED_DEAL + 1).is_none());
        // Deal 617's head row, the other published layout.
        let heads: Vec<Card> = Game::numbered(617).unwrap().cascades().iter().map(|column| column[0]).collect();
        assert_eq!(
            heads,
            [
                card(Diamonds, 7),
                card(Diamonds, 1),
                card(Clubs, 5),
                card(Spades, 3),
                card(Spades, 5),
                card(Clubs, 8),
                card(Diamonds, 2),
                card(Hearts, 1),
            ]
        );
    }

    #[test]
    fn a_random_game_is_the_same_for_the_same_seed_and_never_the_unwinnable_deal() {
        for seed in [0, 1, 42, 1_700_000_000, u64::MAX] {
            let game = Game::random(seed);
            assert_eq!(Game::random(seed), game, "seed {seed}");
            let number = game.deal_number().expect("a random game is a numbered deal");
            assert!((1..=MAX_NUMBERED_DEAL).contains(&number));
            assert_ne!(number, UNWINNABLE_DEAL);
            assert_eq!(game, Game::numbered(number).unwrap());
        }
        assert_ne!(Game::random(1), Game::random(2));
    }

    #[test]
    fn sequences_descend_in_alternating_colours_and_land_the_same_way() {
        let mut game = blank();
        game.position.cascades[0] = vec![card(Hearts, 9), card(Spades, 8), card(Diamonds, 7)];
        game.position.cascades[1] = vec![card(Clubs, 10)];
        game.position.cascades[2] = vec![card(Hearts, 10)];
        game.position.cascades[3] = vec![card(Diamonds, 9)];
        assert_eq!(game.sequence_len(0, 0), 3);
        assert_eq!(game.sequence_len(0, 1), 2);
        assert_eq!(game.sequence_len(0, 3), 0);
        assert_eq!(game.sequence_len(8, 0), 0);
        // The whole sequence lands on the black ten, not on the red ten (same colour
        // as its head) and not on the nine (wrong rank).
        assert!(game.can_move(Move::new(cascade(0), cascade(1), 3)));
        assert!(!game.can_move(Move::new(cascade(0), cascade(2), 3)));
        assert!(!game.can_move(Move::new(cascade(0), cascade(3), 3)));
        // A shorter suffix is its own sequence: the black eight lands on the red nine.
        assert!(game.can_move(Move::new(cascade(0), cascade(3), 2)));
        // Buried disorder is not a sequence at all.
        game.position.cascades[4] = vec![card(Hearts, 9), card(Hearts, 8)];
        assert_eq!(game.sequence_len(4, 0), 0);
        assert!(!game.can_move(Move::new(cascade(4), cascade(1), 2)));
        assert!(game.can_move(Move::single(cascade(4), Pile::FreeCell(0))));
        // Nonsense moves are refused, not panicked on.
        assert!(!game.can_move(Move::new(cascade(0), cascade(1), 0)));
        assert!(!game.can_move(Move::new(cascade(0), cascade(0), 1)));
        assert!(!game.can_move(Move::single(cascade(99), cascade(1))));
        assert!(!game.can_move(Move::single(cascade(0), Pile::FreeCell(99))));
        assert!(!game.apply(Move::new(cascade(0), cascade(2), 3)));
        assert_eq!(game.moves(), 0);
        assert!(game.apply(Move::new(cascade(0), cascade(1), 3)));
        assert_eq!(game.cascades()[1], [card(Clubs, 10), card(Hearts, 9), card(Spades, 8), card(Diamonds, 7)]);
        assert!(game.cascades()[0].is_empty());
        assert_eq!(game.moves(), 1);
        assert!(game.started());
    }

    #[test]
    fn free_cells_hold_one_card_and_empty_cascades_take_anything_that_fits_the_capacity() {
        let mut game = blank();
        game.position.cascades[0] = vec![card(Hearts, 9), card(Spades, 8)];
        game.position.free[0] = Some(card(Clubs, 13));
        // One card at a time into a free cell, and only into an empty one.
        assert!(!game.can_move(Move::new(cascade(0), Pile::FreeCell(1), 2)));
        assert!(!game.can_move(Move::single(cascade(0), Pile::FreeCell(0))));
        assert!(game.apply(Move::single(cascade(0), Pile::FreeCell(1))));
        assert_eq!(game.top(Pile::FreeCell(1)), Some(card(Spades, 8)));
        // Out of a free cell onto a cascade or into an empty cascade.
        assert!(game.can_move(Move::single(Pile::FreeCell(0), cascade(5))));
        assert!(game.apply(Move::single(Pile::FreeCell(0), cascade(5))));
        assert_eq!(game.top(cascade(5)), Some(card(Clubs, 13)));
        // A whole sequence into an empty cascade, king-headed or not.
        assert!(game.can_move(Move::single(cascade(0), cascade(6))));
        game.position.cascades[1] = vec![card(Diamonds, 5), card(Clubs, 4)];
        assert!(game.can_move(Move::new(cascade(1), cascade(6), 2)));
        // Free cell to free cell is a relocation the rules allow.
        assert!(game.can_move(Move::single(Pile::FreeCell(1), Pile::FreeCell(2))));
    }

    #[test]
    fn foundations_climb_by_suit_from_the_ace_and_never_give_a_card_back() {
        let mut game = blank();
        game.position.cascades[0] = vec![card(Hearts, 2), card(Hearts, 1)];
        game.position.cascades[1] = vec![card(Hearts, 3)];
        let hearts = Pile::Foundation(Game::foundation_for(Hearts));
        assert_eq!(Game::foundation_suit(Game::foundation_for(Hearts)), Some(Hearts));
        assert_eq!(Game::foundation_suit(4), None);
        // The ace belongs in the hearts slot, not in the clubs slot.
        assert!(!game.can_move(Move::single(cascade(0), Pile::Foundation(Game::foundation_for(Clubs)))));
        // The three cannot jump the queue while the ace and two are still out.
        assert!(!game.can_move(Move::single(cascade(1), hearts)));
        assert!(game.move_to_foundation(cascade(0)));
        assert!(game.move_to_foundation(cascade(0)));
        assert_eq!(game.foundations()[Game::foundation_for(Hearts)], [card(Hearts, 1), card(Hearts, 2)]);
        assert_eq!(game.home_count(), 2);
        assert_eq!(game.cards_remaining(), 50);
        assert!(game.move_to_foundation(cascade(1)));
        // Home is home.
        assert!(!game.can_move(Move::single(hearts, cascade(3))));
        assert!(!game.can_move(Move::single(hearts, Pile::FreeCell(0))));
        assert!(!game.move_to_foundation(hearts));
        assert!(!game.move_to_foundation(cascade(7)), "an empty cascade has nothing to send");
    }

    #[test]
    fn supermove_capacity_follows_the_classic_formula() {
        let mut game = blank();
        // Four free cells and eight empty cascades: (1 + 4) * 2^8, and one cascade
        // fewer of buffer when the destination is itself empty.
        assert_eq!(game.max_supermove(false), 5 << 8);
        assert_eq!(game.max_supermove(true), 5 << 7);
        // Fill the board: no free cells, no empty cascades, only single cards move.
        game.position.free = [Some(card(Clubs, 13)); FREE_CELLS];
        for cascade in &mut game.position.cascades {
            cascade.push(card(Spades, 13));
        }
        assert_eq!(game.max_supermove(false), 1);
        assert_eq!(game.max_supermove(true), 1);
        // Two free cells and three empty cascades: (1 + 2) * 2^3 = 24, or 12 into an
        // empty cascade.
        game.position.free[0] = None;
        game.position.free[1] = None;
        for index in 0..3 {
            game.position.cascades[index].clear();
        }
        assert_eq!(game.empty_free_cells(), 2);
        assert_eq!(game.empty_cascades(), 3);
        assert_eq!(game.max_supermove(false), 24);
        assert_eq!(game.max_supermove(true), 12);
    }

    #[test]
    fn a_sequence_longer_than_the_capacity_cannot_move_until_room_is_made() {
        let mut game = blank();
        game.position.cascades[0] = vec![card(Hearts, 9), card(Spades, 8), card(Diamonds, 7)];
        game.position.cascades[1] = vec![card(Clubs, 10)];
        // No buffers at all: free cells full, every other cascade occupied.
        game.position.free = [Some(card(Clubs, 13)); FREE_CELLS];
        for index in 2..CASCADES {
            game.position.cascades[index].push(card(Spades, 13));
        }
        assert!(!game.can_move(Move::new(cascade(0), cascade(1), 3)));
        assert!(!game.can_move(Move::new(cascade(0), cascade(1), 2)), "even two need a buffer");
        assert!(!game.can_move(Move::single(cascade(0), cascade(1))), "the seven does not fit the ten");
        // One free cell: capacity two. The pair moves, the triple still does not.
        game.position.free[0] = None;
        assert!(!game.can_move(Move::new(cascade(0), cascade(1), 2)), "the eight does not fit the ten");
        game.position.cascades[1] = vec![card(Diamonds, 9)];
        assert!(game.can_move(Move::new(cascade(0), cascade(1), 2)));
        assert!(!game.can_move(Move::new(cascade(0), cascade(1), 3)));
        // Two free cells: capacity three, the whole sequence goes.
        game.position.free[1] = None;
        game.position.cascades[1] = vec![card(Clubs, 10)];
        assert!(game.apply(Move::new(cascade(0), cascade(1), 3)));
        // An empty cascade as destination spends itself: with one empty cascade and
        // no free cells, only a single card may land in it.
        let mut game = blank();
        game.position.cascades[0] = vec![card(Hearts, 9), card(Spades, 8)];
        game.position.free = [Some(card(Clubs, 13)); FREE_CELLS];
        for index in 2..CASCADES {
            game.position.cascades[index].push(card(Spades, 13));
        }
        assert!(!game.can_move(Move::new(cascade(0), cascade(1), 2)));
        assert!(game.can_move(Move::single(cascade(0), cascade(1))));
        // The same pair onto a fitting card uses the empty cascade as buffer instead.
        game.position.cascades[2] = vec![card(Clubs, 10)];
        assert!(game.can_move(Move::new(cascade(0), cascade(2), 2)));
    }

    #[test]
    fn undo_walks_back_through_the_whole_history() {
        let mut game = Game::numbered(1).unwrap();
        let dealt = game.clone();
        assert!(!game.undo());
        // Deal 1 exposes the six of clubs on cascade 4 and the ten of clubs on
        // cascade 7; park one, then the other, then move a king-headed card out.
        let first = game.legal_moves()[0];
        assert!(game.apply(first));
        let after_first = game.clone();
        let second = game.legal_moves()[0];
        assert!(game.apply(second));
        assert_eq!(game.moves(), 2);
        assert_eq!(game.undo_depth(), 2);
        assert!(game.undo());
        assert_eq!(game.position, after_first.position);
        assert_eq!(game.moves(), 1);
        assert!(game.undo());
        assert_eq!(game.position, dealt.position);
        assert_eq!(game.moves(), 0);
        assert!(!game.can_undo());
        assert!(!game.undo());
        // A new move after undoing starts a fresh branch; the old future is gone.
        assert!(game.apply(first));
        assert_eq!(game.undo_depth(), 1);
        assert!(game.undo());
        assert_eq!(game.position, dealt.position);
    }

    #[test]
    fn only_safe_cards_go_home_automatically() {
        let mut game = blank();
        game.position.cascades[0] = vec![card(Clubs, 1)];
        game.position.cascades[1] = vec![card(Hearts, 3)];
        game.position.cascades[2] = vec![card(Hearts, 1)];
        game.position.cascades[3] = vec![card(Hearts, 2)];
        game.position.free[0] = Some(card(Spades, 1));
        // Aces are always safe. The three of hearts is not: the black twos might
        // still need to land on it, and neither black foundation has climbed at all.
        assert!(game.is_safe_foundation(card(Clubs, 1)));
        assert!(!game.is_safe_foundation(card(Hearts, 3)));
        // The exposed ace of hearts goes, then the two beneath the three's cascade
        // neighbour, and the three still waits.
        assert_eq!(game.auto_move_safe(), 4, "three aces and the two of hearts");
        assert_eq!(game.top(cascade(1)), Some(card(Hearts, 3)));
        assert_eq!(game.moves(), 4);
        assert_eq!(game.undo_depth(), 4, "each automatic card undoes on its own");
        // Once both black foundations hold their twos, the three has no work left.
        game.position.foundations[Game::foundation_for(Clubs)].push(card(Clubs, 2));
        game.position.foundations[Game::foundation_for(Spades)].push(card(Spades, 2));
        assert!(game.is_safe_foundation(card(Hearts, 3)));
        assert_eq!(game.safe_auto_moves().len(), 1);
        assert_eq!(game.auto_move_safe(), 1);
        assert!(game.cascades()[1].is_empty());
        assert_eq!(game.auto_move_safe(), 0, "nothing left to send");
        // A card its foundation is not ready for is never safe, however high the
        // opposite foundations stand.
        assert!(!game.is_safe_foundation(card(Diamonds, 13)));
    }

    #[test]
    fn a_constructed_finish_wins_and_stops_the_clock() {
        let mut game = blank();
        for (slot, suit) in Suit::ALL.into_iter().enumerate() {
            game.position.foundations[slot] = (1..=12).map(|rank| card(suit, rank)).collect();
        }
        game.position.cascades[0] = vec![card(Clubs, 13)];
        game.position.cascades[1] = vec![card(Diamonds, 13)];
        game.position.cascades[2] = vec![card(Hearts, 13)];
        game.position.free[0] = Some(card(Spades, 13));
        assert!(!game.won());
        assert_eq!(game.cards_remaining(), 4);
        assert!(!game.advance_time(5), "the clock waits for the first move");
        assert_eq!(game.auto_move_safe(), 4);
        assert!(game.won());
        assert_eq!(game.cards_remaining(), 0);
        assert_eq!(game.home_count(), 52);
        assert!(!game.is_stuck(), "a won game is not stuck");
        assert!(!game.advance_time(5), "the clock stops at the win");
        // Undoing the winning card un-wins the game.
        assert!(game.undo());
        assert!(!game.won());
        assert_eq!(game.cards_remaining(), 1);
    }

    #[test]
    fn the_clock_runs_from_the_first_move_and_undo_does_not_wind_it_back() {
        let mut game = Game::numbered(1).unwrap();
        assert!(!game.advance_time(10));
        assert_eq!(game.seconds(), 0);
        let mv = game.legal_moves()[0];
        assert!(game.apply(mv));
        assert!(game.advance_time(30));
        assert_eq!(game.seconds(), 30);
        assert!(game.undo());
        assert_eq!(game.seconds(), 30);
        assert!(!game.advance_time(0));
    }

    #[test]
    fn legal_moves_offer_each_destination_once_and_skip_no_op_relocations() {
        let mut game = blank();
        game.position.cascades[0] = vec![card(Hearts, 9), card(Spades, 8)];
        game.position.cascades[1] = vec![card(Clubs, 10)];
        let moves = game.legal_moves();
        // The sequence onto the ten, and each exposed card into the first empty free
        // cell; the eight also into the first empty cascade. Not a whole cascade
        // relocated into an empty cascade (the ten alone included), and no duplicate
        // empty destinations.
        assert!(moves.contains(&Move::new(cascade(0), cascade(1), 2)));
        assert!(moves.contains(&Move::single(cascade(0), Pile::FreeCell(0))));
        assert!(moves.contains(&Move::single(cascade(0), cascade(2))));
        assert!(!moves.contains(&Move::single(cascade(1), cascade(2))), "a one-card cascade relocated is a no-op");
        assert!(!moves.contains(&Move::new(cascade(0), cascade(2), 2)), "whole-cascade relocation is a no-op");
        assert_eq!(moves.iter().filter(|mv| matches!(mv.to, Pile::FreeCell(_))).count(), 2);
        assert_eq!(moves.iter().filter(|mv| mv.to == cascade(3)).count(), 0, "only the first empty cascade");
        assert!(!game.is_stuck());
        // A board of kings with full free cells has nowhere to go.
        let mut stuck = blank();
        stuck.position.free = [Some(card(Clubs, 13)); FREE_CELLS];
        for column in &mut stuck.position.cascades {
            column.push(card(Spades, 13));
        }
        assert!(stuck.legal_moves().is_empty());
        assert!(stuck.is_stuck());
    }

    #[test]
    fn a_position_round_trips_and_a_broken_one_is_refused() {
        let game = Game::numbered(617).unwrap();
        let rebuilt = Game::from_position(*game.free_cells(), game.foundations().clone(), game.cascades().clone())
            .expect("a dealt position is a whole deck");
        assert_eq!(rebuilt.cascades(), game.cascades());
        assert_eq!(rebuilt.deal_number(), None);
        let mut rebuilt = rebuilt;
        assert!(rebuilt.set_deal_number(Some(617)));
        assert!(!rebuilt.set_deal_number(Some(0)));
        assert_eq!(rebuilt.deal_number(), Some(617));
        // A duplicated card (and so a missing one) is refused.
        let mut cascades = game.cascades().clone();
        cascades[0][0] = cascades[1][0];
        assert!(Game::from_position(*game.free_cells(), game.foundations().clone(), cascades).is_none());
        // A foundation out of order is refused even with the whole deck present:
        // swap the ace of clubs out of its cascade into its foundation under a two.
        let mut cascades = game.cascades().clone();
        let mut foundations = game.foundations().clone();
        let mut taken = Vec::new();
        for column in &mut cascades {
            column.retain(|card| {
                if card.suit == Clubs && card.rank <= 2 {
                    taken.push(*card);
                    false
                } else {
                    true
                }
            });
        }
        taken.sort_by_key(|card| std::cmp::Reverse(card.rank));
        foundations[Game::foundation_for(Clubs)] = taken;
        assert!(Game::from_position(*game.free_cells(), foundations, cascades).is_none());
    }

    #[test]
    fn statistics_record_results_and_survive_their_text_form() {
        let mut stats = Statistics::default();
        assert_eq!(stats.win_percentage(), None);
        stats.record_win(300);
        stats.record_win(240);
        stats.record_loss();
        stats.record_win(400);
        assert_eq!(stats.played, 4);
        assert_eq!(stats.won, 3);
        assert_eq!(stats.best_seconds, Some(240), "only a faster win replaces the best");
        assert_eq!(stats.current_streak, 1);
        assert_eq!(stats.best_streak, 2);
        assert_eq!(stats.win_percentage(), Some(75));
        stats.record_loss();
        stats.record_loss();
        assert_eq!(stats.current_streak, -2);
        assert_eq!(stats.best_streak, 2);
        let text = stats.to_text();
        assert_eq!(Statistics::parse(&text), stats);
        assert!(text.contains("best_seconds = 240\r\n"), "{text}");
        // No win yet: no best time line, and it reads back as none.
        let mut fresh = Statistics::default();
        fresh.record_loss();
        assert!(!fresh.to_text().contains("best_seconds"));
        assert_eq!(Statistics::parse(&fresh.to_text()), fresh);
        // Garbage is ignored, and impossible records are clamped.
        assert_eq!(Statistics::parse(""), Statistics::default());
        assert_eq!(Statistics::parse("played = soon\nwon = 9\nnonsense\n"), Statistics::default());
        let clamped = Statistics::parse("played = 2\nwon = 9\nbest_seconds = 90\n");
        assert_eq!(clamped.won, 2);
        assert_eq!(clamped.best_seconds, Some(90));
        stats.reset();
        assert_eq!(stats, Statistics::default());
    }
}
