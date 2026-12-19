//! FreeCell rules, as pure logic: the board (four free cells, four foundations, eight
//! cascades), the numbered deals, legal moves including supermoves, undo, safe
//! automatic foundation moves, the clock and the statistics the program remembers
//! between runs. The window that paints it and feeds clicks back as [`Move`]s is
//! [`window`] at the end of this file; the rules above it know nothing about eras or
//! pixels.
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
/// Vista/7 FreeCell numbers deals to a million (measured on Athrio's
/// ISOs 2026-12-19); the classic 32,000 are the same deals.
pub const MAX_NUMBERED_DEAL: u32 = 1_000_000;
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

// ---------------------------------------------------------------------------
// The window: FreeCell as a program of the classic looks (95 to 7 shipped it).
// It paints with Solitaire's card pictures (`crate::solitaire::art`, the same
// deck the classic games shared) on the green table, and turns clicks, drags
// and keys into the rules above. The Windows host (`programs/freecell`) only
// opens it, feeds it the clock and keeps its settings file.
// ---------------------------------------------------------------------------

pub mod window {
    use super::{CASCADES, FOUNDATIONS, FREE_CELLS, Game, MAX_NUMBERED_DEAL, Move, Pile, Statistics};
    use crate::fb::{Framebuffer, Icon, Rect};
    use crate::kit::{self, Button, Effect, Form, Key, Mods, Press};
    use crate::card_games::{Appearance, Background, DeckStyle};
    use crate::paint::{Mark, Menu, MenuEntry};
    use crate::solitaire::art;
    use crate::solitaire::game::{Card, Suit};
    use crate::text::Fonts;
    use crate::theme::{Era, Theme, rgb};
    use crate::window::{self, ButtonLook, Frame, TitleButton, TitleLook};

    pub const TITLE: &str = "FreeCell";
    pub const MENUS: [&str; 2] = ["&Game", "&Help"];

    /// The board: eight card columns with the classic spacing, and the status
    /// line under it. Fixed size, as the classic program's window was.
    const BOARD: Rect = Rect::new(window::FRAME, window::CLIENT_Y_WITH_MENU, 626, 438);
    const STATUS_H: i32 = 18;
    pub const SIZE: (i32, i32) = (BOARD.w + 2 * window::FRAME, BOARD.bottom() + STATUS_H + window::FRAME);
    const FELT: u32 = 0xFF00_8000;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Command {
        NewGame,
        SelectGame,
        Restart,
        Undo,
        Hint,
        Statistics,
        Options,
        ChangeAppearance,
        Deck(DeckStyle),
        Background(Background),
        AutoMove,
        Sound,
        Exit,
        HelpTopics,
        About,
    }

    impl Command {
        fn label(self) -> &'static str {
            match self {
                Self::NewGame => "&New Game\tF2",
                Self::SelectGame => "&Select Game...",
                Self::Restart => "&Restart This Game",
                Self::Undo => "&Undo\tCtrl+Z",
                Self::Hint => "&Hint\tH",
                Self::Statistics => "S&tatistics\tF4",
                Self::Options => "&Options\tF5",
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
                Self::AutoMove => "A&uto Move",
                Self::Sound => "&Sound",
                Self::Exit => "E&xit",
                Self::HelpTopics => "&Help Topics\tF1",
                Self::About => "&About FreeCell",
            }
        }
    }

    const GAME_MENU: &[Option<Command>] = &[
        Some(Command::NewGame),
        Some(Command::SelectGame),
        Some(Command::Restart),
        None,
        Some(Command::Undo),
        None,
        Some(Command::Statistics),
        Some(Command::AutoMove),
        Some(Command::Sound),
        None,
        Some(Command::Exit),
    ];
    const VISTA_MENU: &[Option<Command>] = &[
        Some(Command::NewGame),
        Some(Command::SelectGame),
        Some(Command::Restart),
        None,
        Some(Command::Undo),
        Some(Command::Hint),
        None,
        Some(Command::Statistics),
        Some(Command::Options),
        Some(Command::ChangeAppearance),
        Some(Command::Deck(DeckStyle::Classic)),
        Some(Command::Deck(DeckStyle::Hearts)),
        Some(Command::Deck(DeckStyle::Seasons)),
        Some(Command::Deck(DeckStyle::LargePrint)),
        Some(Command::Background(Background::ClassicFelt)),
        Some(Command::Background(Background::RedHearts)),
        Some(Command::Background(Background::GreenNature)),
        Some(Command::Background(Background::RedFelt)),
        Some(Command::Background(Background::BrownFelt)),
        Some(Command::AutoMove),
        Some(Command::Sound),
        None,
        Some(Command::Exit),
    ];
    const HELP_MENU: &[Option<Command>] = &[Some(Command::HelpTopics), None, Some(Command::About)];

    fn entries(menu: usize, vista7: bool) -> &'static [Option<Command>] {
        match menu {
            0 if vista7 => VISTA_MENU,
            0 => GAME_MENU,
            1 => HELP_MENU,
            _ => &[],
        }
    }

    /// The command a menu row runs (`None`: a separator or no such row), as the
    /// host's menu tracker reports the row the person chose.
    pub fn command_at(menu: usize, row: usize, vista7: bool) -> Option<Command> {
        entries(menu, vista7).get(row).copied().flatten()
    }

    /// The program's own sounds: short, soft synthesized tones (no Microsoft
    /// samples), gentle on purpose. The host plays them from memory.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Cue {
        Move,
        Foundation,
        Refused,
        Win,
    }

    impl Cue {
        pub fn wave(self) -> &'static [u8] {
            static MOVE: [u8; 44 + 2205] = melody(&[(440, 60), (587, 40)]);
            static FOUNDATION: [u8; 44 + 2646] = melody(&[(659, 60), (880, 60)]);
            static REFUSED: [u8; 44 + 1985] = melody(&[(196, 90)]);
            static WIN: [u8; 44 + 11025] = melody(&[(523, 110), (659, 110), (784, 110), (1047, 170)]);
            match self {
                Self::Move => &MOVE,
                Self::Foundation => &FOUNDATION,
                Self::Refused => &REFUSED,
                Self::Win => &WIN,
            }
        }
    }

    /// A RIFF/WAVE of triangle tones at 22,050 Hz, 8-bit mono, low amplitude
    /// with a short fade on each note so nothing clicks.
    const fn melody<const N: usize>(notes: &[(u32, u32)]) -> [u8; N] {
        let mut bytes = [128u8; N];
        let rate = 22_050u32;
        let fields: &[&[u8]] = &[
            b"RIFF",
            &(N as u32 - 8).to_le_bytes(),
            b"WAVEfmt ",
            &16u32.to_le_bytes(),
            &1u16.to_le_bytes(),
            &1u16.to_le_bytes(),
            &rate.to_le_bytes(),
            &rate.to_le_bytes(),
            &1u16.to_le_bytes(),
            &8u16.to_le_bytes(),
            b"data",
            &((N - 44) as u32).to_le_bytes(),
        ];
        let mut at = 0;
        let mut i = 0;
        while i < fields.len() {
            let mut j = 0;
            while j < fields[i].len() {
                bytes[at] = fields[i][j];
                at += 1;
                j += 1;
            }
            i += 1;
        }
        let mut sample = 0usize;
        let mut n = 0;
        while n < notes.len() {
            let (freq, ms) = notes[n];
            let count = (rate * ms / 1000) as usize;
            let mut s = 0;
            while s < count && 44 + sample < N {
                // Triangle wave, phase in thousandths of a cycle.
                let phase = (s as u32 * freq * 1000 / rate) % 1000;
                let tri = if phase < 500 { phase as i32 * 2 - 500 } else { 1500 - phase as i32 * 2 };
                let edge = if s < count - s { s } else { count - s };
                let fade = if edge * 40 / count > 40 { 40 } else { edge * 40 / count } as i32;
                bytes[44 + sample] = (128 + tri * fade / 500) as u8;
                sample += 1;
                s += 1;
            }
            n += 1;
        }
        bytes
    }

    /// What the window asks the host to do besides repaint.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Event {
        Cue(Cue),
        /// Statistics or an option changed: write the settings file.
        SettingsChanged,
    }

    /// The program's own picture, drawn here (a card on the green table):
    /// 32×32, shrunk for 16. At most 16 colours, as the icon resource wants.
    pub fn program_icon(size: i32) -> Icon {
        let mut fb = Framebuffer::new(32, 32, 0);
        fb.fill(Rect::new(1, 1, 30, 30), FELT);
        fb.frame(Rect::new(1, 1, 30, 30), rgb(0x004000), rgb(0x004000));
        // The card, leaning on nothing: white with a black edge.
        fb.fill(Rect::new(9, 4, 15, 24), rgb(0xffffff));
        fb.frame(Rect::new(9, 4, 15, 24), rgb(0), rgb(0));
        draw_suit(&mut fb, Suit::Spades, 16, 12, 5, rgb(0));
        draw_suit(&mut fb, Suit::Hearts, 16, 22, 4, rgb(0xff0000));
        let icon = Icon { width: 32, height: 32, pixels: fb.pixels };
        if size == 32 {
            icon
        } else if size < 32 {
            icon.downscaled(size.max(1))
        } else {
            let pixels =
                (0..size * size)
                    .map(|i| icon.pixels[((i / size) * 32 / size * 32 + (i % size) * 32 / size) as usize])
                    .collect();
            Icon { width: size, height: size, pixels }
        }
    }

    fn disc(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, color: u32) {
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                if (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r {
                    fb.set(x, y, color);
                }
            }
        }
    }

    /// A suit sign of half-size `r` centred at (cx, cy), drawn from discs and
    /// triangles: our own art, used on the empty foundations and the icon.
    fn draw_suit(fb: &mut Framebuffer, suit: Suit, cx: i32, cy: i32, r: i32, color: u32) {
        let tri = |fb: &mut Framebuffer, top: i32, bottom: i32, half: i32| {
            let rows = (bottom - top).abs().max(1);
            for i in 0..=rows {
                let y = if bottom > top { top + i } else { top - i };
                let w = half * i / rows;
                fb.hline(cx - w, y, 2 * w + 1, color);
            }
        };
        match suit {
            Suit::Diamonds => {
                for dy in -r..=r {
                    let w = r - dy.abs();
                    fb.hline(cx - w, cy + dy, 2 * w + 1, color);
                }
            }
            Suit::Hearts => {
                disc(fb, cx - r / 2, cy - r / 2, r / 2, color);
                disc(fb, cx + r / 2, cy - r / 2, r / 2, color);
                tri(fb, cy + r, cy - r / 2, r);
            }
            Suit::Spades => {
                disc(fb, cx - r / 2, cy + r / 3, r / 2, color);
                disc(fb, cx + r / 2, cy + r / 3, r / 2, color);
                tri(fb, cy - r, cy + r / 3, r);
                tri(fb, cy + r, cy + r / 2, r / 3);
            }
            Suit::Clubs => {
                disc(fb, cx, cy - r / 2, r / 2, color);
                disc(fb, cx - r / 2, cy + r / 4, r / 2, color);
                disc(fb, cx + r / 2, cy + r / 4, r / 2, color);
                tri(fb, cy + r, cy + r / 3, r / 3);
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Part {
        Icon,
        Minimize,
        Maximize,
        Close,
        Menu(usize),
        Board,
        TitleMenu,
        KeyMenu,
        Ask(Command),
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Overlay {
        Help,
        About,
        Statistics,
        Options,
        Appearance,
        Won,
        SelectGame(String),
    }

    struct Drag {
        from: Pile,
        count: usize,
        cards: Vec<Card>,
        /// Where inside the lifted cards the pointer grabbed them.
        grip: (i32, i32),
        at: (i32, i32),
        moved: bool,
    }

    /// The menu bar's state, the games' shared way (`solitaire::menu`).
    #[derive(Clone, Debug, Default)]
    struct MenuBar {
        titles: Vec<Rect>,
        hot: Option<usize>,
        chosen: Option<usize>,
        open: bool,
        keyboard: bool,
        keys: bool,
    }

    enum MenuAction {
        Handled,
        Open(usize),
        Run(Command),
        SystemMenu,
    }

    impl MenuBar {
        fn layout(&mut self, fonts: &Fonts) {
            self.titles = window::menu_bar_layout(fonts, &MENUS);
        }
        fn title_rect(&self, menu: usize) -> Option<Rect> {
            self.titles.get(menu).copied()
        }
        fn hit(&self, x: i32, y: i32) -> Option<usize> {
            self.titles.iter().position(|r| r.contains(x, y))
        }
        fn looks(&self) -> [TitleLook; 2] {
            std::array::from_fn(|i| match (self.chosen, self.hot) {
                (Some(chosen), _) if chosen == i => TitleLook::Chosen,
                (None, Some(hot)) if hot == i => TitleLook::Hot,
                _ => TitleLook::Plain,
            })
        }
        fn show_keys(&self, era: Era) -> bool {
            era != Era::Win2000 || self.keys
        }
        fn leave(&mut self) {
            self.chosen = None;
            self.open = false;
            self.keyboard = false;
            self.keys = false;
        }
        fn show_menu(&mut self, menu: Option<usize>) {
            if let Some(i) = menu {
                self.chosen = Some(i);
                self.open = true;
            } else {
                self.leave();
            }
        }
        fn back_to_bar(&mut self, menu: usize) {
            self.chosen = Some(menu);
            self.open = false;
            self.keyboard = true;
            self.keys = true;
        }
        fn reached_by_keyboard(&mut self, keyboard: bool) {
            self.keyboard = keyboard;
            self.keys |= keyboard;
        }
        fn hover(&mut self, x: i32, y: i32, era: Era) -> bool {
            let hot = self.hit(x, y);
            std::mem::replace(&mut self.hot, hot) != hot && era == Era::Win2000
        }
        fn pointer_left(&mut self, era: Era) -> bool {
            self.hot.take().is_some() && era == Era::Win2000
        }
        fn menu_key(&mut self) {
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
        fn access(&mut self, ch: char) -> Option<MenuAction> {
            match ch.to_ascii_lowercase() {
                'g' => Some(self.open_by_keyboard(0)),
                'h' => Some(self.open_by_keyboard(1)),
                ' ' => Some(MenuAction::SystemMenu),
                _ => None,
            }
        }
        fn typed(&mut self, ch: char) -> Option<MenuAction> {
            if self.chosen.is_some() && !self.open && ch.is_ascii_alphabetic() { self.access(ch) } else { None }
        }
        fn key(&mut self, key: Key, mods: Mods) -> Option<MenuAction> {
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
            if key != Key::Modifier {
                self.keys = false;
            }
            match (key, mods.ctrl, mods.shift) {
                (Key::Other(0x70), false, false) => Some(MenuAction::Run(Command::HelpTopics)),
                (Key::Other(0x71), false, false) => Some(MenuAction::Run(Command::NewGame)),
                (Key::Other(0x73), false, false) => Some(MenuAction::Run(Command::Statistics)),
                (Key::Other(0x74), false, false) => Some(MenuAction::Run(Command::Options)),
                (Key::Other(0x76), false, false) => Some(MenuAction::Run(Command::ChangeAppearance)),
                (Key::Other(0x48), false, false) => Some(MenuAction::Run(Command::Hint)),
                _ => None,
            }
        }
    }

    pub struct FreeCellWindow {
        pub era: Era,
        pub game: Game,
        pub stats: Statistics,
        pub sound: bool,
        /// Vista/7 look: measured menu, appearance, Classic Felt.
        pub vista7: bool,
        pub appearance: Appearance,
        pub auto_move: bool,
        menus: MenuBar,
        active: bool,
        pressed: Option<Part>,
        selected: Option<(Pile, usize)>,
        hint: Option<super::Move>,
        drag: Option<Drag>,
        peek: Option<(usize, usize)>,
        overlay: Option<Overlay>,
        /// This game's result is already in the statistics.
        recorded: bool,
        events: Vec<Event>,
        icon: Icon,
    }

    /// Where a pile's slot sits in the window.
    fn pile_origin(pile: Pile) -> (i32, i32) {
        let col = |i: usize| BOARD.x + 8 + i as i32 * (art::WIDTH + 6);
        match pile {
            Pile::FreeCell(i) => (col(i), BOARD.y + 8),
            Pile::Foundation(i) => (col(FREE_CELLS + i), BOARD.y + 8),
            Pile::Cascade(i) => (col(i), BOARD.y + 8 + art::HEIGHT + 14),
        }
    }

    /// The overlap between cascade cards, squeezed so a long cascade fits.
    fn cascade_step(len: usize) -> i32 {
        if len <= 1 {
            return 24;
        }
        let room = BOARD.bottom() - 8 - (BOARD.y + 8 + art::HEIGHT + 14) - art::HEIGHT;
        (room / (len as i32 - 1)).clamp(8, 24)
    }

    fn card_rect(pile: Pile, index: usize, len: usize) -> Rect {
        let (x, y) = pile_origin(pile);
        let dy = match pile {
            Pile::Cascade(_) => index as i32 * cascade_step(len),
            _ => 0,
        };
        Rect::new(x, y + dy, art::WIDTH, art::HEIGHT)
    }

    impl FreeCellWindow {
        pub fn new(era: Era, game: Game, stats: Statistics, sound: bool, auto_move: bool) -> Self {
            Self {
                era,
                game,
                stats,
                sound,
                vista7: false,
                appearance: Appearance::default(),
                auto_move,
                menus: MenuBar::default(),
                active: true,
                pressed: None,
                selected: None,
                hint: None,
                drag: None,
                peek: None,
                overlay: None,
                recorded: false,
                events: Vec::new(),
                icon: program_icon(16),
            }
        }

        pub fn set_era(&mut self, era: Era) {
            self.era = era;
            self.menus.leave();
        }

        pub fn take_events(&mut self) -> Vec<Event> {
            std::mem::take(&mut self.events)
        }

        fn cue(&mut self, cue: Cue) {
            if self.sound {
                self.events.push(Event::Cue(cue));
            }
        }

        /// The settings file's text: the statistics, then the options. Lines of
        /// the person's own in `existing` are kept; ours are replaced.
        pub fn settings_merged_into(&self, existing: &str) -> String {
            const OURS: [&str; 7] =
                ["played", "won", "best_seconds", "current_streak", "best_streak", "sound", "auto_move"];
            let mut out = String::new();
            for line in existing.lines() {
                let key = line.split('=').next().map(str::trim).unwrap_or("");
                if !line.starts_with('#')
                    && !OURS.contains(&key)
                    && !Appearance::owns_key(key)
                    && !line.trim().is_empty()
                {
                    out.push_str(line);
                    out.push_str("\r\n");
                }
            }
            out.push_str(&self.stats.to_text());
            out.push_str(if self.sound { "sound = on\r\n" } else { "sound = off\r\n" });
            out.push_str(&self.appearance.to_text());
            out.push_str(if self.auto_move { "auto_move = on\r\n" } else { "auto_move = off\r\n" });
            out
        }

        /// Reads the settings file: statistics and options, defaults for the rest.
        pub fn apply_settings(&mut self, text: &str) {
            self.appearance.apply_text(text);
            self.stats = Statistics::parse(text);
            for line in text.lines() {
                let Some((key, value)) = line.split_once('=') else { continue };
                match (key.trim(), value.trim()) {
                    ("sound", "off") => self.sound = false,
                    ("sound", "on") => self.sound = true,
                    ("auto_move", "off") => self.auto_move = false,
                    ("auto_move", "on") => self.auto_move = true,
                    _ => {}
                }
            }
        }

        /// A game given up counts as a loss, once, when the next one starts.
        fn abandon(&mut self) {
            if self.game.started() && !self.game.won() && !self.recorded {
                self.stats.record_loss();
                self.events.push(Event::SettingsChanged);
            }
            self.recorded = false;
            self.selected = None;
            self.drag = None;
            self.peek = None;
            self.overlay = None;
        }

        pub fn new_game(&mut self, seed: u64) {
            self.abandon();
            self.game = Game::random(seed);
        }

        pub fn select_game(&mut self, number: u32) -> bool {
            let Some(game) = Game::numbered(number) else { return false };
            self.abandon();
            self.game = game;
            true
        }

        pub fn restart(&mut self) {
            if let Some(number) = self.game.deal_number() {
                self.select_game(number);
            }
        }

        pub fn undo(&mut self) -> bool {
            let done = self.game.undo();
            if done {
                self.selected = None;
                if matches!(self.overlay, Some(Overlay::Won)) {
                    self.overlay = None;
                }
            }
            done
        }

        /// One second of the game clock; true when the status line changed.
        pub fn tick_second(&mut self) -> bool {
            self.game.advance_time(1)
        }

        pub fn clock_running(&self) -> bool {
            self.game.started() && !self.game.won()
        }

        /// After a move the player made: safe cards go home by themselves (if
        /// the option is on), and a win is recorded once and celebrated.
        fn after_move(&mut self, to_foundation: bool) {
            if self.auto_move {
                self.game.auto_move_safe();
            }
            if self.game.won() {
                if !self.recorded {
                    self.stats.record_win(self.game.seconds());
                    self.recorded = true;
                    self.events.push(Event::SettingsChanged);
                }
                self.overlay = Some(Overlay::Won);
                self.cue(Cue::Win);
            } else {
                self.cue(if to_foundation { Cue::Foundation } else { Cue::Move });
            }
        }

        /// Tries to move `count` cards (or fewer, the most that may go) from
        /// `from` to `to`: a supermove that cannot all go still moves what can.
        fn try_move(&mut self, from: Pile, to: Pile, count: usize) -> bool {
            if from == to {
                return false;
            }
            for n in (1..=count).rev() {
                if self.game.apply(Move::new(from, to, n)) {
                    self.selected = None;
                    self.after_move(matches!(to, Pile::Foundation(_)));
                    return true;
                }
            }
            false
        }

        /// The pile and card index at a point, topmost card first.
        fn card_at(&self, x: i32, y: i32) -> Option<(Pile, usize)> {
            for i in 0..CASCADES {
                let len = self.game.cascades()[i].len();
                for index in (0..len).rev() {
                    if card_rect(Pile::Cascade(i), index, len).contains(x, y) {
                        return Some((Pile::Cascade(i), index));
                    }
                }
            }
            for pile in Pile::ALL[..FREE_CELLS + FOUNDATIONS].iter().copied() {
                if card_rect(pile, 0, 1).contains(x, y) {
                    return Some((pile, 0));
                }
            }
            None
        }

        /// The pile a drop at (x, y) aims at: the slot under the point, or the
        /// cascade column under it anywhere in the cascade area.
        fn pile_at(&self, x: i32, y: i32) -> Option<Pile> {
            if let Some((pile, _)) = self.card_at(x, y) {
                return Some(pile);
            }
            if y >= BOARD.y + 8 + art::HEIGHT + 14 && BOARD.contains(x, y) {
                let col = ((x - BOARD.x - 8) / (art::WIDTH + 6)).clamp(0, CASCADES as i32 - 1);
                return Some(Pile::Cascade(col as usize));
            }
            None
        }

        /// How many cards a press on (pile, index) may lift; 0: none.
        fn lift_count(&self, pile: Pile, index: usize) -> usize {
            match pile {
                Pile::FreeCell(i) => usize::from(self.game.free_cells()[i].is_some()),
                Pile::Foundation(_) => 0,
                Pile::Cascade(i) => self.game.sequence_len(i, index),
            }
        }

        pub fn menu(&self, index: usize) -> Menu {
            let entries = entries(index, self.vista7)
                .iter()
                .map(|entry| match entry {
                    Some(cmd) => MenuEntry {
                        disabled: *cmd == Command::Undo && !self.game.can_undo(),
                        mark: match cmd {
                            Command::Sound if self.sound => Some(Mark::Check),
                            Command::Deck(deck) if *deck == self.appearance.deck => Some(Mark::Bullet),
                            Command::Background(bg) if *bg == self.appearance.background => {
                                Some(Mark::Bullet)
                            }
                            Command::AutoMove if self.auto_move => Some(Mark::Check),
                            _ => None,
                        },
                        ..MenuEntry::item(cmd.label(), None)
                    },
                    None => MenuEntry::separator(),
                })
                .collect();
            let mut menu = Menu::new(entries);
            menu.show_keys = self.menus.show_keys(self.era);
            if self.menus.keyboard && !menu.entries.is_empty() {
                menu.hover = Some(0);
            }
            menu
        }

        pub fn title_rect(&self, index: usize) -> Option<Rect> {
            self.menus.title_rect(index)
        }
        pub fn show_menu(&mut self, menu: Option<usize>) {
            self.menus.show_menu(menu);
        }
        pub fn back_to_bar(&mut self, index: usize) {
            self.menus.back_to_bar(index);
        }
        pub fn reached_by_keyboard(&mut self, keyboard: bool) {
            self.menus.reached_by_keyboard(keyboard);
        }

        /// Carries out a menu command that needs nothing from the host.
        /// False: the host's turn (New Game wants a seed, Exit closes).
        pub fn command(&mut self, command: Command) -> bool {
            match command {
                Command::SelectGame => {
                    let number = self.game.deal_number().map_or(String::new(), |n| n.to_string());
                    self.overlay = Some(Overlay::SelectGame(number));
                }
                Command::Restart => self.restart(),
                Command::Undo => {
                    self.undo();
                }
                Command::Hint => self.show_hint(),
                Command::Statistics => self.overlay = Some(Overlay::Statistics),
                Command::Options => self.overlay = Some(Overlay::Options),
                Command::ChangeAppearance => self.overlay = Some(Overlay::Appearance),
                Command::Deck(deck) => {
                    self.appearance.deck = deck;
                    self.events.push(Event::SettingsChanged);
                }
                Command::Background(background) => {
                    self.appearance.background = background;
                    self.events.push(Event::SettingsChanged);
                }
                Command::AutoMove => {
                    self.auto_move = !self.auto_move;
                    self.events.push(Event::SettingsChanged);
                    if self.auto_move {
                        let before = self.game.home_count();
                        self.game.auto_move_safe();
                        if self.game.home_count() != before {
                            self.after_move(true);
                        }
                    }
                }
                Command::Sound => {
                    self.sound = !self.sound;
                    self.events.push(Event::SettingsChanged);
                }
                Command::HelpTopics => self.overlay = Some(Overlay::Help),
                Command::About => self.overlay = Some(Overlay::About),
                Command::NewGame | Command::Exit => return false,
            }
            true
        }

        /// Hint (H): frame the first legal move, preferring a foundation.
        pub fn show_hint(&mut self) {
            let moves = self.game.legal_moves();
            self.hint = moves
                .iter()
                .copied()
                .find(|mv| matches!(mv.to, Pile::Foundation(_)))
                .or_else(|| moves.first().copied());
            if let Some(mv) = self.hint {
                self.selected = Some((mv.from, mv.count));
            }
        }

        fn status_message(&self) -> String {
            if self.game.won() {
                return "You win!".to_string();
            }
            if self.game.is_stuck() {
                return "No moves left. Undo, restart, or deal a new game.".to_string();
            }
            if self.hint.is_some() {
                return "Hint: the selected card has a move.".to_string();
            }
            match self.selected {
                Some((_, 1)) => "Card selected: click where it goes.".to_string(),
                Some((_, n)) => format!("{n} cards selected: click where they go."),
                None => "Drag a card, or click it, then its place.".to_string(),
            }
        }

        fn overlay_lines(&self, overlay: &Overlay) -> (String, Vec<String>) {
            match overlay {
                Overlay::Help => (
                    "How to play FreeCell".to_string(),
                    vec![
                        "Build each foundation up in suit from ace to king.".into(),
                        "In the cascades, lay cards down in alternating colours.".into(),
                        "A free cell holds one card. Empty cascades take any card.".into(),
                        "A sequence moves at once when the free cells and empty".into(),
                        "cascades could have shuffled it across one card at a time.".into(),
                        "".into(),
                        "Drag cards, or click a card and then its place.".into(),
                        "Double-click sends a card to its foundation.".into(),
                        "Hold the right button on a card to see it whole.".into(),
                        "F2 new game, Ctrl+Z undo. Deals are numbered 1 to 1000000,".into(),
                        "the classic numbers: the same number, the same deal.".into(),
                    ],
                ),
                Overlay::About => (
                    "About FreeCell".to_string(),
                    vec![
                        "FreeCell for Bevel Frutivia.".into(),
                        "Recreated natively: the numbered deals behave as the".into(),
                        "classic game's did, with our own window and sounds.".into(),
                        "No Microsoft code or assets are used.".into(),
                    ],
                ),
                Overlay::Statistics => {
                    let s = &self.stats;
                    let pct = s.win_percentage().map_or("-".to_string(), |p| format!("{p}%"));
                    let best = s.best_seconds.map_or("-".to_string(), |t| format!("{t} seconds"));
                    (
                        "Statistics".to_string(),
                        vec![
                            format!("Games played: {}", s.played),
                            format!("Games won: {}", s.won),
                            format!("Win rate: {pct}"),
                            format!("Best winning time: {best}"),
                            format!("Current streak: {}", s.current_streak),
                            format!("Best winning streak: {}", s.best_streak),
                        ],
                    )
                }

                Overlay::Options => (
                    "Options".to_string(),
                    vec![
                        format!("Sound: {}", if self.sound { "on" } else { "off" }),
                        "F2 new game, Ctrl+Z undo, H hint.".into(),
                        "Statistics F4, Change Appearance F7.".into(),
                    ],
                ),
                Overlay::Appearance => (
                    "Change Appearance".to_string(),
                    vec![
                        format!("Deck: {} (Game menu)", self.appearance.deck.name()),
                        format!("Background: {} (Game menu)", self.appearance.background.name()),
                        "Classic, Hearts, Seasons and Large Print decks;".into(),
                        "five felt and nature backgrounds.".into(),
                    ],
                ),
                Overlay::Won => (
                    "You win!".to_string(),
                    vec![
                        format!(
                            "Game {} in {} moves and {} seconds.",
                            self.game.deal_number().map_or("-".to_string(), |n| n.to_string()),
                            self.game.moves(),
                            self.game.seconds()
                        ),
                        "Press F2 for a new game.".into(),
                    ],
                ),
                Overlay::SelectGame(number) => (
                    "Select Game".to_string(),
                    vec![
                        format!("Game number (1 to {MAX_NUMBERED_DEAL}):"),
                        format!("{number}_"),
                        "Enter deals it, Esc cancels.".into(),
                    ],
                ),
            }
        }

        fn paint_overlay(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, overlay: &Overlay) {
            let (title, lines) = self.overlay_lines(overlay);
            let w = lines
                .iter()
                .map(|l| fonts.regular.measure(l))
                .max()
                .unwrap_or(0)
                .max(fonts.bold.measure(&title))
                + 32;
            let h = 34 + lines.len() as i32 * 15 + 22;
            let box_rect = Rect::new((SIZE.0 - w) / 2, (SIZE.1 - h) / 2, w, h);
            let c = &theme.colors;
            fb.fill(box_rect, c.face);
            fb.frame(box_rect, c.highlight, c.dark_shadow);
            fb.frame(box_rect.inset(1, 1, 1, 1), c.light, c.shadow);
            fonts.bold.draw(fb, box_rect.x + 16, box_rect.y + 10, &title, c.text);
            for (i, line) in lines.iter().enumerate() {
                fonts.regular.draw(fb, box_rect.x + 16, box_rect.y + 32 + i as i32 * 15, line, c.text);
            }
            if !matches!(overlay, Overlay::SelectGame(_)) {
                let hint = "Click or press Esc to close";
                let x = box_rect.right() - 16 - fonts.regular.measure(hint);
                fonts.regular.draw(fb, x, box_rect.bottom() - 18, hint, c.shadow);
            }
        }

        fn paint_board(&self, fb: &mut Framebuffer) {
            fb.fill(BOARD, if self.vista7 { self.appearance.background.color() } else { FELT });
            let lifted: Option<(Pile, usize)> = self.drag.as_ref().map(|d| (d.from, d.count));
            for pile in Pile::ALL {
                let cards = self.game.pile_cards(pile);
                let (x, y) = pile_origin(pile);
                if cards.is_empty() {
                    art::slot(fb, x, y, self.era, art::Slot::Empty);
                    if let Pile::Foundation(i) = pile {
                        let suit = Suit::ALL[i];
                        let color = if suit.red() { rgb(0x800000) } else { rgb(0x004000) };
                        draw_suit(fb, suit, x + art::WIDTH / 2, y + art::HEIGHT / 2, 12, color);
                    }
                    continue;
                }
                let hidden_from = match lifted {
                    Some((from, count)) if from == pile => cards.len() - count,
                    _ => cards.len(),
                };
                for (index, card) in cards.iter().enumerate().take(hidden_from) {
                    let r = card_rect(pile, index, cards.len());
                    let selected = self.drag.is_none()
                        && self.selected.is_some_and(|(p, n)| p == pile && index >= cards.len() - n);
                    art::face(fb, r.x, r.y, self.era, *card, selected);
                }
            }
            if let Some((col, index)) = self.peek
                && let Some(card) = self.game.cascades()[col].get(index)
            {
                let r = card_rect(Pile::Cascade(col), index, self.game.cascades()[col].len());
                art::face(fb, r.x, r.y, self.era, *card, false);
            }
            if let Some(drag) = &self.drag {
                let (x, y) = (drag.at.0 - drag.grip.0, drag.at.1 - drag.grip.1);
                let step = cascade_step(drag.cards.len().max(2)).min(24);
                for (i, card) in drag.cards.iter().enumerate() {
                    art::face(fb, x, y + i as i32 * step, self.era, *card, false);
                }
            }
        }
    }

    fn button_for(part: Part) -> Option<TitleButton> {
        match part {
            Part::Minimize => Some(TitleButton::Minimize),
            Part::Maximize => Some(TitleButton::Maximize),
            Part::Close => Some(TitleButton::Close),
            _ => None,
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

    impl Form for FreeCellWindow {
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
            let buttons = [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close].map(|button| ButtonLook {
                button,
                rect: window::title_button_rect(SIZE.0, button),
                pressed: self.pressed.and_then(button_for) == Some(button),
                // Fixed size, as the classic program: Maximize is grayed out.
                enabled: button != TitleButton::Maximize,
            });
            window::paint_frame(
                fb,
                theme,
                fonts,
                &Frame { era: self.era, title: TITLE, icon: Some(&self.icon), active: self.active, buttons: &buttons },
            );
            let rects: Vec<Rect> = (0..MENUS.len()).filter_map(|i| self.menus.title_rect(i)).collect();
            if rects.len() == MENUS.len() {
                window::paint_menu_bar(
                    fb,
                    theme,
                    fonts,
                    self.era,
                    &MENUS,
                    &rects,
                    &self.menus.looks(),
                    self.menus.show_keys(self.era),
                    self.active,
                );
            }
            self.paint_board(fb);
            // The status line: the message, then the counters at the right.
            let c = &theme.colors;
            let status = Rect::new(BOARD.x, BOARD.bottom(), BOARD.w, STATUS_H);
            fb.fill(status, c.face);
            fb.hline(status.x, status.y, status.w, c.shadow);
            fonts.regular.draw(fb, status.x + 4, status.y + 3, &self.status_message(), c.text);
            let counters = format!(
                "Game #{}   Moves: {}   Cards left: {}   Time: {}",
                self.game.deal_number().map_or("-".to_string(), |n| n.to_string()),
                self.game.moves(),
                self.game.cards_remaining(),
                self.game.seconds()
            );
            let x = status.right() - 4 - fonts.regular.measure(&counters);
            fonts.regular.draw(fb, x, status.y + 3, &counters, c.text);
            if let Some(overlay) = &self.overlay {
                self.paint_overlay(fb, theme, fonts, overlay);
            }
        }

        fn hit(&self, x: i32, y: i32) -> Option<Part> {
            if let Some(i) = self.menus.hit(x, y) {
                return Some(Part::Menu(i));
            }
            [Part::Icon, Part::Minimize, Part::Maximize, Part::Close, Part::Board]
                .into_iter()
                .find(|&part| self.rect(part).is_some_and(|r| r.contains(x, y)))
        }

        fn rect(&self, part: Part) -> Option<Rect> {
            if let Some(button) = button_for(part) {
                return Some(window::title_button_rect(SIZE.0, button));
            }
            match part {
                Part::Icon => Some(Rect::new(window::FRAME + 2, window::FRAME + 1, 16, 16)),
                Part::Menu(i) => self.menus.title_rect(i),
                Part::Board => Some(BOARD),
                _ => None,
            }
        }

        fn enabled(&self, part: Part) -> bool {
            part != Part::Maximize
        }
        fn focus(&self) -> Part {
            Part::Board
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
            Part::Board
        }
        fn escape(&self) -> Part {
            Part::Board
        }

        fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
            if let Some(Overlay::SelectGame(number)) = &mut self.overlay {
                match key {
                    Key::Escape => self.overlay = None,
                    Key::Enter => {
                        let chosen = number.parse::<u32>().ok();
                        self.overlay = None;
                        if let Some(n) = chosen {
                            if !self.select_game(n) {
                                self.cue(Cue::Refused);
                            }
                        }
                    }
                    Key::Other(0x08) => {
                        number.pop();
                    }
                    // Digits arrive as typed characters (`typed`), not here:
                    // the host sends both a key and a character for them.
                    _ => {}
                }
                return Some(Vec::new());
            }
            if key == Key::Escape {
                if self.overlay.take().is_none() {
                    self.selected = None;
                }
                return Some(Vec::new());
            }
            if mods.ctrl && key == Key::Other(u16::from(b'Z')) {
                self.undo();
                return Some(Vec::new());
            }
            if let Some(action) = self.menus.key(key, mods) {
                return Some(menu_effect(Some(action)));
            }
            Some(Vec::new())
        }

        fn alt_key(&mut self, key: Key) -> bool {
            if key == Key::Modifier {
                self.menus.keys = true;
            }
            false
        }
        fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
            menu_effect(self.menus.access(ch))
        }
        fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
            if let Some(Overlay::SelectGame(number)) = &mut self.overlay {
                if ch.is_ascii_digit() && number.len() < 5 {
                    number.push(ch);
                }
                return Vec::new();
            }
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
            if self.overlay.is_some() {
                if !matches!(self.overlay, Some(Overlay::SelectGame(_))) {
                    self.overlay = None;
                }
                return Press::Done;
            }
            match part {
                Some(Part::Board) => {
                    let Some((pile, index)) = self.card_at(x, y).or_else(|| self.pile_at(x, y).map(|p| (p, 0))) else {
                        self.selected = None;
                        return Press::Done;
                    };
                    // A click on another pile while cards are selected puts them there.
                    if let Some((from, count)) = self.selected
                        && from != pile
                    {
                        if self.try_move(from, pile, count) {
                            return Press::Done;
                        }
                        self.cue(Cue::Refused);
                    }
                    let count = self.lift_count(pile, index);
                    if count == 0 {
                        self.selected = None;
                        return Press::Done;
                    }
                    let cards = self.game.pile_cards(pile);
                    let lifted = cards[cards.len() - count..].to_vec();
                    let origin = card_rect(pile, cards.len() - count, cards.len());
                    self.selected = Some((pile, count));
                    self.drag = Some(Drag {
                        from: pile,
                        count,
                        cards: lifted,
                        grip: (x - origin.x, y - origin.y),
                        at: (x, y),
                        moved: false,
                    });
                    Press::Grab(Part::Board, 0)
                }
                Some(p @ (Part::Minimize | Part::Close)) => Press::Hold(p),
                Some(p @ (Part::Icon | Part::Menu(_))) => Press::Act(p),
                Some(Part::Maximize) => Press::Done,
                None => Press::Nothing,
                _ => Press::Done,
            }
        }

        fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
            if self.hit(x, y) == Some(Part::Icon) {
                return Some(vec![Effect::Close]);
            }
            if self.overlay.is_some() {
                return Some(Vec::new());
            }
            if let Some((pile, index)) = self.card_at(x, y) {
                let len = self.game.pile_cards(pile).len();
                if index + 1 == len && self.game.move_to_foundation(pile) {
                    self.selected = None;
                    self.drag = None;
                    self.after_move(true);
                }
            }
            Some(Vec::new())
        }

        fn drag(&mut self, _part: Part, _grab_y: i32, _value: i32, x: i32, y: i32) -> bool {
            match &mut self.drag {
                Some(drag) if drag.at != (x, y) => {
                    drag.moved = true;
                    drag.at = (x, y);
                    true
                }
                _ => false,
            }
        }

        fn dropped(&mut self, _part: Part, x: i32, y: i32) -> Vec<Effect<Part>> {
            let Some(drag) = self.drag.take() else { return Vec::new() };
            if !drag.moved {
                return Vec::new(); // A click: the selection stands.
            }
            // Aim with the middle of the lifted top card.
            let cx = x - drag.grip.0 + art::WIDTH / 2;
            let cy = y - drag.grip.1 + art::HEIGHT / 2;
            match self.pile_at(cx, cy) {
                Some(to) if to != drag.from => {
                    if !self.try_move(drag.from, to, drag.count) {
                        self.cue(Cue::Refused);
                        self.selected = None;
                    }
                }
                _ => self.selected = None,
            }
            Vec::new()
        }

        fn button(&mut self, button: Button, down: bool, x: i32, y: i32) -> Vec<Effect<Part>> {
            if button != Button::Right {
                return Vec::new();
            }
            if !down {
                self.peek = None;
                if kit::TITLE_ROWS.contains(&y) && matches!(self.hit(x, y), None | Some(Part::Icon)) {
                    return vec![Effect::Activate(Part::TitleMenu)];
                }
                return Vec::new();
            }
            if let Some((Pile::Cascade(col), index)) = self.card_at(x, y) {
                self.peek = Some((col, index));
            }
            Vec::new()
        }

        fn set_active(&mut self, active: bool) {
            self.active = active;
            if !active {
                self.drag = None;
                self.peek = None;
                self.menus.leave();
            }
        }
        fn hover(&mut self, x: i32, y: i32) -> bool {
            self.menus.hover(x, y, self.era)
        }
        fn pointer_left(&mut self) -> bool {
            self.menus.pointer_left(self.era)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::kit::Controller;
        use crate::text::Font;
        use crate::theme;

        fn window() -> FreeCellWindow {
            FreeCellWindow::new(Era::Win98, Game::numbered(1).unwrap(), Statistics::default(), true, true)
        }

        fn fonts() -> (Font, Font) {
            (
                Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap(),
                Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap(),
            )
        }

        #[test]
        fn click_click_and_drag_move_cards_and_undo_takes_them_back() {
            // Deal 1: cascade 5 (index 4) ends with the 6 of clubs. Free cells
            // start empty.
            let mut form = window();
            let mut input = Controller::default();
            // Click the exposed 5 of hearts (cascade 4, last card), then a free cell.
            let from = card_rect(Pile::Cascade(4), 5, 6);
            input.mouse_down(&mut form, from.x + 10, from.y + 10);
            input.mouse_up(&mut form, from.x + 10, from.y + 10);
            assert_eq!(form.selected, Some((Pile::Cascade(4), 1)));
            let cell = card_rect(Pile::FreeCell(0), 0, 1);
            input.mouse_down(&mut form, cell.x + 10, cell.y + 10);
            input.mouse_up(&mut form, cell.x + 10, cell.y + 10);
            assert_eq!(form.game.free_cells()[0].map(|c| c.rank), Some(6));
            assert_eq!(form.game.moves(), 1);
            assert!(form.undo());
            assert_eq!(form.game.moves(), 0);
            // Drag the same card to another free cell instead.
            input.mouse_down(&mut form, from.x + 10, from.y + 10);
            let cell2 = card_rect(Pile::FreeCell(1), 0, 1);
            input.mouse_move(&mut form, cell2.x + 10, cell2.y + 10);
            input.mouse_up(&mut form, cell2.x + 10, cell2.y + 10);
            assert_eq!(form.game.free_cells()[1].map(|c| c.rank), Some(6));
        }

        #[test]
        fn double_click_sends_a_card_home_and_select_game_deals_by_number() {
            // A whole deck dealt so the ace of clubs is exposed on cascade 1.
            let mut deck: Vec<Card> = Suit::ALL
                .into_iter()
                .flat_map(|suit| (1..=13).map(move |rank| Card { suit, rank }))
                .collect();
            deck.retain(|c| *c != Card { suit: Suit::Clubs, rank: 1 });
            let mut cascades: [Vec<Card>; CASCADES] = Default::default();
            for (i, card) in deck.into_iter().enumerate() {
                cascades[i % CASCADES].push(card);
            }
            cascades[0].push(Card { suit: Suit::Clubs, rank: 1 });
            let game = Game::from_position([None; FREE_CELLS], Default::default(), cascades).unwrap();
            let mut form = FreeCellWindow::new(Era::Win98, game, Statistics::default(), true, true);
            let ace = card_rect(Pile::Cascade(0), 7, 8);
            form.double_click(ace.x + 10, ace.y + 10);
            assert_eq!(form.game.foundations()[0].len(), 1);
            // Select Game: type 617, Enter.
            assert!(form.command(Command::SelectGame));
            for ch in "617".chars() {
                form.typed(ch);
            }
            // The prompt started with the current number; clear it first is the
            // person's job, so deal what was typed after clearing via keys.
            form.key(Key::Escape, Mods::default());
            assert!(form.command(Command::SelectGame));
            for _ in 0..5 {
                form.key(Key::Other(0x08), Mods::default());
            }
            for ch in "617".chars() {
                form.typed(ch);
            }
            form.key(Key::Enter, Mods::default());
            assert_eq!(form.game.deal_number(), Some(617));
            assert_eq!(form.game.moves(), 0);
        }

        #[test]
        fn giving_up_counts_a_loss_and_settings_round_trip() {
            let mut form = window();
            let cell = card_rect(Pile::FreeCell(0), 0, 1);
            let from = card_rect(Pile::Cascade(4), 5, 6);
            let mut input = Controller::default();
            input.mouse_down(&mut form, from.x + 10, from.y + 10);
            input.mouse_up(&mut form, from.x + 10, from.y + 10);
            input.mouse_down(&mut form, cell.x + 10, cell.y + 10);
            input.mouse_up(&mut form, cell.x + 10, cell.y + 10);
            form.new_game(42);
            assert_eq!(form.stats.played, 1);
            assert_eq!(form.stats.current_streak, -1);
            form.sound = false;
            let text = form.settings_merged_into("# mine\r\nnote = keep me\r\nplayed = 99\r\n");
            assert!(text.contains("note = keep me\r\n"), "{text}");
            assert!(text.contains("played = 1\r\n"), "{text}");
            let mut other = window();
            other.apply_settings(&text);
            assert_eq!(other.stats, form.stats);
            assert!(!other.sound && other.auto_move);
        }

        #[test]
        fn the_window_paints_and_the_menus_line_up() {
            let (regular, bold) = fonts();
            let fonts = Fonts { regular: &regular, bold: &bold };
            let mut form = window();
            form.layout(&fonts);
            let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0);
            form.paint(&mut fb, theme::theme(Era::Win98), &fonts);
            assert_eq!(fb.get(BOARD.x + 2, BOARD.y + 2), FELT);
            assert_eq!(form.menu(0).entries.len(), GAME_MENU.len());
            assert_eq!(command_at(0, 0, false), Some(Command::NewGame));
            assert_eq!(command_at(0, 3, false), None);
            assert_eq!(command_at(1, 2, false), Some(Command::About));
            for size in [16, 32] {
                let icon = program_icon(size);
                assert_eq!((icon.width, icon.height), (size, size));
                assert!(icon.pixels.iter().any(|&p| p >> 24 != 0));
            }
            // The sounds are RIFF waves.
            for cue in [Cue::Move, Cue::Foundation, Cue::Refused, Cue::Win] {
                assert_eq!(&cue.wave()[..4], b"RIFF");
            }
        }
    }
}
