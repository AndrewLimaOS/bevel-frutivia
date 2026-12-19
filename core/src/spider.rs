//! Spider Solitaire rules, as pure logic: two decks (104 cards) dealt over ten
//! columns, a stock of five deals of ten, sequences built down in any suit but
//! only lifted together when they run down in one suit, and a completed
//! king-to-ace run of one suit leaving the board — eight of those win. The
//! window that paints it and feeds clicks back as [`Move`]s is [`window`] at
//! the end of this file; the rules above it know nothing about eras or pixels.
//!
//! The rules are the classic Microsoft game's (the one shipped from Windows ME
//! and XP to Windows 7), reimplemented from their description; no Microsoft
//! code or assets are used:
//!
//! - Difficulty is the number of suits in the two decks: one suit (eight
//!   copies of every spade), two suits (four copies each of spades and
//!   hearts) or four suits (two copies of everything).
//! - The first four columns are dealt six cards and the other six five, only
//!   each column's top card face up; the remaining fifty cards are the stock,
//!   dealt one onto every column at a time, five deals in all. Dealing is
//!   refused while any column stands empty.
//! - Any card may be laid on the card one rank above it, whatever the suits,
//!   and an empty column takes any card or sequence; but a sequence only
//!   moves together when it descends in a single suit.
//! - A king-to-ace run of one suit at a column's exposed end is removed by
//!   itself, turning up whatever it covered. Eight removals win the game.
//! - The score starts at 500, loses one point per move (dealing from the
//!   stock counts as a move) and gains a hundred per sequence removed. It is
//!   not floored at zero.

use crate::solitaire::game::{Card, Suit};

/// Columns the deal is spread over.
pub const COLUMNS: usize = 10;
/// Cards in the two decks together.
pub const DECK_CARDS: usize = 104;
/// Deals waiting in the stock at the start, ten cards each.
pub const STOCK_DEALS: usize = 5;
/// Completed king-to-ace sequences that win the game.
pub const SEQUENCES_TO_WIN: usize = 8;
/// The score every game starts from.
pub const START_SCORE: i32 = 500;
/// Points a completed sequence adds.
pub const SEQUENCE_POINTS: i32 = 100;

/// How many suits the two decks are made of: the classic three difficulties.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    /// Easy: spades only, eight copies of each rank.
    #[default]
    OneSuit,
    /// Medium: spades and hearts, four copies of each card.
    TwoSuits,
    /// Hard: all four suits, two copies of each card.
    FourSuits,
}

impl Difficulty {
    pub const ALL: [Self; 3] = [Self::OneSuit, Self::TwoSuits, Self::FourSuits];

    /// The suits in the decks, in dealing order.
    pub fn suits(self) -> &'static [Suit] {
        match self {
            Self::OneSuit => &[Suit::Spades],
            Self::TwoSuits => &[Suit::Spades, Suit::Hearts],
            Self::FourSuits => &Suit::ALL,
        }
    }

    /// 1, 2 or 4: the number the settings file remembers.
    pub fn suit_count(self) -> u32 {
        self.suits().len() as u32
    }

    pub fn from_suit_count(count: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|difficulty| difficulty.suit_count() == count)
    }

    /// How many copies of each card the two decks hold at this difficulty.
    pub fn copies(self) -> usize {
        SEQUENCES_TO_WIN / self.suits().len()
    }

    /// XP words: Easy/Medium/Difficult.
    pub fn label_xp(self) -> &'static str {
        match self {
            Self::OneSuit => "Easy",
            Self::TwoSuits => "Medium",
            Self::FourSuits => "Difficult",
        }
    }

    /// Vista/7 words: Beginner/Intermediate/Advanced.
    pub fn label_vista7(self) -> &'static str {
        match self {
            Self::OneSuit => "Beginner",
            Self::TwoSuits => "Intermediate",
            Self::FourSuits => "Advanced",
        }
    }

    /// The menu's words for it.
    pub fn label(self) -> &'static str {
        match self {
            Self::OneSuit => "1 Suit (Easy)",
            Self::TwoSuits => "2 Suits (Medium)",
            Self::FourSuits => "4 Suits (Hard)",
        }
    }

    /// The settings file's key prefix for this difficulty's statistics.
    fn key(self) -> &'static str {
        match self {
            Self::OneSuit => "one_suit",
            Self::TwoSuits => "two_suits",
            Self::FourSuits => "four_suits",
        }
    }
}

/// One card as it sits in a column: the card, and whether it is turned up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedCard {
    pub card: Card,
    pub face_up: bool,
}

impl PlacedCard {
    pub fn up(card: Card) -> Self {
        Self { card, face_up: true }
    }

    pub fn down(card: Card) -> Self {
        Self { card, face_up: false }
    }
}

/// Taking `count` cards from the exposed end of column `from` and putting them
/// on column `to`. The count is more than one only for a sequence descending
/// in one suit (see [`Game::movable_len`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: usize,
    pub to: usize,
    pub count: usize,
}

impl Move {
    pub fn new(from: usize, to: usize, count: usize) -> Self {
        Self { from, to, count }
    }
}

/// The board at one moment. Kept whole so undo is a stack of these.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Position {
    /// Each column from its head (first dealt) to its exposed end.
    columns: [Vec<PlacedCard>; COLUMNS],
    /// The stock, dealt from its end: the last card goes onto column 0 of the
    /// next deal, the one before it onto column 1, and so on.
    stock: Vec<Card>,
    /// The suits of the sequences already removed, in removal order.
    completed: Vec<Suit>,
    moves: u32,
    score: i32,
}

impl Position {
    fn empty() -> Self {
        Self { columns: Default::default(), stock: Vec::new(), completed: Vec::new(), moves: 0, score: START_SCORE }
    }

    /// Turns up a column's exposed card if it is still face down.
    fn flip_exposed(&mut self, column: usize) {
        if let Some(top) = self.columns[column].last_mut() {
            top.face_up = true;
        }
    }

    /// Removes a king-to-ace run of one suit from a column's exposed end, if
    /// one is sitting there, turning up what it covered. True when one left.
    fn collect_completed(&mut self, column: usize) -> bool {
        let cards = &self.columns[column];
        if cards.len() < 13 {
            return false;
        }
        let run = &cards[cards.len() - 13..];
        let suit = run[0].card.suit;
        let whole = run
            .iter()
            .enumerate()
            .all(|(i, placed)| placed.face_up && placed.card.suit == suit && placed.card.rank == 13 - i as u8);
        if !whole {
            return false;
        }
        let keep = self.columns[column].len() - 13;
        self.columns[column].truncate(keep);
        self.completed.push(suit);
        self.score = self.score.saturating_add(SEQUENCE_POINTS);
        self.flip_exposed(column);
        true
    }
}

/// One game of Spider Solitaire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    position: Position,
    /// Every earlier position, oldest first. Undo pops; there is no redo, and
    /// a new move after undoing simply continues from where undo left off.
    history: Vec<Position>,
    difficulty: Difficulty,
    /// The clock runs from the first successful move or deal until the win.
    started: bool,
    seconds: u32,
}

/// A splitmix64 step, so nearby seeds (two clock readings a second apart)
/// deal unrelated games.
fn next_random(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

impl Game {
    /// A fresh game at `difficulty`, shuffled from `seed`: the same seed
    /// always deals the same game, which keeps tests and replays honest.
    /// The first four columns get six cards, the other six five, only each
    /// top card face up; fifty cards wait in the stock.
    pub fn new(difficulty: Difficulty, seed: u64) -> Self {
        let mut deck: Vec<Card> = Vec::with_capacity(DECK_CARDS);
        for _ in 0..difficulty.copies() {
            for &suit in difficulty.suits() {
                for rank in 1..=13 {
                    deck.push(Card { suit, rank });
                }
            }
        }
        debug_assert_eq!(deck.len(), DECK_CARDS);
        let mut state = seed;
        for i in (1..deck.len()).rev() {
            let j = (next_random(&mut state) % (i as u64 + 1)) as usize;
            deck.swap(i, j);
        }
        let mut position = Position::empty();
        // Dealt round the columns: 54 cards give the first four columns six
        // and the rest five.
        for (index, card) in deck.drain(..54).enumerate() {
            position.columns[index % COLUMNS].push(PlacedCard::down(card));
        }
        for column in 0..COLUMNS {
            position.flip_exposed(column);
        }
        position.stock = deck;
        Self { position, history: Vec::new(), difficulty, started: false, seconds: 0 }
    }

    /// Rebuilds a game from a saved or constructed position. The position
    /// must account for both decks exactly — every card of the difficulty's
    /// suits, the right number of copies, counting each completed sequence
    /// as its thirteen cards — face-down cards must form each column's buried
    /// prefix with the exposed card face up, and the stock must hold whole
    /// deals of ten. Anything else is refused rather than repaired. The move
    /// count starts at zero and the score at [`START_SCORE`] plus the points
    /// of the sequences already removed, the closest a rebuilt position can
    /// honestly claim.
    pub fn from_position(
        difficulty: Difficulty,
        columns: [Vec<PlacedCard>; COLUMNS],
        stock: Vec<Card>,
        completed: Vec<Suit>,
    ) -> Option<Self> {
        if completed.len() > SEQUENCES_TO_WIN || stock.len() % COLUMNS != 0 || stock.len() > STOCK_DEALS * COLUMNS {
            return None;
        }
        let mut counts = [[0usize; 13]; 4];
        let mut count = |card: Card| -> bool {
            if !(1..=13).contains(&card.rank) {
                return false;
            }
            counts[card.suit as usize][card.rank as usize - 1] += 1;
            true
        };
        for column in &columns {
            let mut seen_face_up = false;
            for placed in column {
                if placed.face_up {
                    seen_face_up = true;
                } else if seen_face_up {
                    return None; // A face-down card on top of face-up ones.
                }
                if !count(placed.card) {
                    return None;
                }
            }
            if column.last().is_some_and(|top| !top.face_up) {
                return None;
            }
        }
        for &card in &stock {
            if !count(card) {
                return None;
            }
        }
        for &suit in &completed {
            for rank in 1..=13 {
                if !count(Card { suit, rank }) {
                    return None;
                }
            }
        }
        for suit in Suit::ALL {
            let want = if difficulty.suits().contains(&suit) { difficulty.copies() } else { 0 };
            if counts[suit as usize].iter().any(|&held| held != want) {
                return None;
            }
        }
        let score = START_SCORE + SEQUENCE_POINTS * completed.len() as i32;
        Some(Self {
            position: Position { columns, stock, completed, moves: 0, score },
            history: Vec::new(),
            difficulty,
            started: false,
            seconds: 0,
        })
    }

    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }

    /// Columns from head to exposed end.
    pub fn columns(&self) -> &[Vec<PlacedCard>; COLUMNS] {
        &self.position.columns
    }

    /// The stock, dealt from its end: the last card is the next one dealt,
    /// onto column 0, the one before it onto column 1, and so on.
    pub fn stock(&self) -> &[Card] {
        &self.position.stock
    }

    /// Deals of ten still waiting in the stock, 0 to [`STOCK_DEALS`].
    pub fn stock_deals(&self) -> usize {
        self.position.stock.len() / COLUMNS
    }

    /// The suits of the sequences already removed, in removal order.
    pub fn completed(&self) -> &[Suit] {
        &self.position.completed
    }

    pub fn completed_count(&self) -> usize {
        self.position.completed.len()
    }

    /// The exposed card of a column, the one a click or a drag starts from.
    pub fn top(&self, column: usize) -> Option<PlacedCard> {
        self.position.columns.get(column).and_then(|cards| cards.last().copied())
    }

    pub fn empty_columns(&self) -> usize {
        self.position.columns.iter().filter(|column| column.is_empty()).count()
    }

    /// Successful moves made, stock deals included. Undoing takes the count
    /// back with the position.
    pub fn moves(&self) -> u32 {
        self.position.moves
    }

    pub fn score(&self) -> i32 {
        self.position.score
    }

    pub fn won(&self) -> bool {
        self.position.completed.len() == SEQUENCES_TO_WIN
    }

    /// Whether the clock is running: it starts on the first move or deal.
    pub fn started(&self) -> bool {
        self.started
    }

    pub fn seconds(&self) -> u32 {
        self.seconds
    }

    /// Advances the clock, returning whether it changed. The clock does not
    /// run before the first move or after the game is won, and undoing never
    /// winds it back.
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

    /// How many cards a sequence starting at `index` in a column runs to: the
    /// length of the exposed suffix from `index` when it is all face up and
    /// descends in one suit to the end, and 0 when it is not (or the index
    /// names no card). A form uses this to decide what a drag may lift;
    /// whether the lifted sequence may land somewhere is [`Game::can_move`]'s
    /// question.
    pub fn movable_len(&self, column: usize, index: usize) -> usize {
        let Some(cards) = self.position.columns.get(column) else { return 0 };
        let Some(suffix) = cards.get(index..) else { return 0 };
        if suffix.is_empty() || !suffix.iter().all(|placed| placed.face_up) {
            return 0;
        }
        let joined = suffix
            .windows(2)
            .all(|pair| pair[0].card.suit == pair[1].card.suit && pair[0].card.rank == pair[1].card.rank + 1);
        if joined { suffix.len() } else { 0 }
    }

    /// The longest sequence that can be lifted from a column right now: every
    /// shorter suffix of it can be lifted too.
    pub fn movable_run(&self, column: usize) -> usize {
        let Some(cards) = self.position.columns.get(column) else { return 0 };
        let mut run = 0;
        for index in (0..cards.len()).rev() {
            if self.movable_len(column, index) == 0 {
                break;
            }
            run = cards.len() - index;
        }
        run
    }

    /// Whether a move is legal right now. Purely the rules: relocating a
    /// whole column into an empty column is legal here even though it changes
    /// nothing ([`Game::legal_moves`] leaves such no-ops out of its list).
    pub fn can_move(&self, mv: Move) -> bool {
        if mv.count == 0 || mv.from >= COLUMNS || mv.to >= COLUMNS || mv.from == mv.to || self.won() {
            return false;
        }
        let source = &self.position.columns[mv.from];
        if mv.count > source.len() || self.movable_len(mv.from, source.len() - mv.count) != mv.count {
            return false;
        }
        let head = source[source.len() - mv.count].card;
        match self.position.columns[mv.to].last() {
            // An empty column takes any card or sequence.
            None => true,
            // Otherwise the head must sit one rank below the exposed card,
            // whatever the suits.
            Some(top) => top.face_up && top.card.rank == head.rank + 1,
        }
    }

    /// Every move worth offering right now, for hints and for telling whether
    /// the game is stuck. Only the first empty column is offered as a
    /// destination (the others are interchangeable), and relocating a whole
    /// column into it is left out because it changes nothing.
    pub fn legal_moves(&self) -> Vec<Move> {
        let first_empty = self.position.columns.iter().position(Vec::is_empty);
        let mut moves = Vec::new();
        for from in 0..COLUMNS {
            for count in 1..=self.movable_run(from) {
                for to in 0..COLUMNS {
                    if to == from {
                        continue;
                    }
                    if self.position.columns[to].is_empty()
                        && (Some(to) != first_empty || count == self.position.columns[from].len())
                    {
                        continue;
                    }
                    let mv = Move::new(from, to, count);
                    if self.can_move(mv) {
                        moves.push(mv);
                    }
                }
            }
        }
        moves
    }

    /// Whether the stock may be dealt: cards remain, the game is not won,
    /// and no column stands empty (the classic refusal).
    pub fn can_deal_stock(&self) -> bool {
        !self.won() && !self.position.stock.is_empty() && self.empty_columns() == 0
    }

    /// Whether anything at all can still be done: a move, or a stock deal.
    pub fn has_moves(&self) -> bool {
        !self.legal_moves().is_empty() || self.can_deal_stock()
    }

    /// Whether no move and no deal remains. A won game is not stuck.
    pub fn is_stuck(&self) -> bool {
        !self.won() && !self.has_moves()
    }

    /// Makes a move if it is legal, recording the position for undo: the
    /// sequence lands, the card it uncovered turns up, a completed
    /// king-to-ace run on the destination leaves by itself, and the score
    /// loses its point (and gains a hundred when a sequence completes).
    /// Returns whether the move happened; an illegal move changes nothing,
    /// clock included.
    pub fn apply(&mut self, mv: Move) -> bool {
        if !self.can_move(mv) {
            return false;
        }
        self.history.push(self.position.clone());
        let position = &mut self.position;
        let source = &mut position.columns[mv.from];
        let lifted: Vec<PlacedCard> = source.split_off(source.len() - mv.count);
        position.flip_exposed(mv.from);
        position.columns[mv.to].extend(lifted);
        position.moves = position.moves.saturating_add(1);
        position.score = position.score.saturating_sub(1).max(0);
        position.collect_completed(mv.to);
        self.started = true;
        true
    }

    /// Deals one face-up card from the stock onto every column, if the rules
    /// allow it ([`Game::can_deal_stock`]). A deal counts as a move for the
    /// counter and the score, and any column the deal completes is removed
    /// by itself. Returns whether the deal happened.
    pub fn deal_stock(&mut self) -> bool {
        if !self.can_deal_stock() {
            return false;
        }
        self.history.push(self.position.clone());
        let position = &mut self.position;
        for column in 0..COLUMNS {
            let card = position.stock.pop().expect("can_deal_stock checked the stock");
            position.columns[column].push(PlacedCard::up(card));
        }
        position.moves = position.moves.saturating_add(1);
        position.score = position.score.saturating_sub(1).max(0);
        // A dealt card can complete a column; in a constructed position the
        // removal can expose another whole run under it, so go round again.
        while (0..COLUMNS).any(|column| position.collect_completed(column)) {}
        self.started = true;
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    /// How many moves and deals can be taken back.
    pub fn undo_depth(&self) -> usize {
        self.history.len()
    }

    /// Takes back the last move or deal, counter, score, flipped cards and
    /// removed sequences included. The clock keeps running. Undoing is
    /// allowed even after the winning move; a form that records statistics
    /// on the win should record them once, not once per arrival at the win.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.history.pop() else { return false };
        self.position = previous;
        true
    }

    /// Where a lifted sequence would best go, for the double-click: a column
    /// it builds on in its own suit first, then any column it fits, then an
    /// empty column. `None` when it fits nowhere.
    pub fn best_destination(&self, from: usize, count: usize) -> Option<usize> {
        (0..COLUMNS)
            .filter(|&to| self.can_move(Move::new(from, to, count)))
            .max_by_key(|&to| {
                let head = self.position.columns[from][self.position.columns[from].len() - count].card;
                let top = self.top(to);
                (
                    top.is_some_and(|placed| placed.card.suit == head.suit),
                    top.is_some(),
                    std::cmp::Reverse(to),
                )
            })
    }

    /// The best move available, for the Hint command: completing a sequence
    /// beats turning a card up, which beats building in suit, which beats
    /// breaking a run or parking in an empty column; longer sequences break
    /// remaining ties. `None` when no move exists — dealing from the stock
    /// may still be possible, which the caller can suggest instead.
    pub fn hint(&self) -> Option<Move> {
        self.legal_moves().into_iter().max_by_key(|mv| self.hint_rank(*mv))
    }

    fn hint_rank(&self, mv: Move) -> (bool, bool, bool, bool, bool, usize) {
        let source = &self.position.columns[mv.from];
        let head = source[source.len() - mv.count].card;
        let below = (mv.count < source.len()).then(|| &source[source.len() - mv.count - 1]);
        let destination = &self.position.columns[mv.to];
        let completes = self.would_complete(mv);
        let flips = below.is_some_and(|placed| !placed.face_up);
        let builds_in_suit = destination.last().is_some_and(|top| top.card.suit == head.suit);
        // Lifting the tail off a longer run of the same suit undoes work,
        // unless the move completes or turns a card up.
        let keeps_run = !below.is_some_and(|placed| {
            placed.face_up && placed.card.suit == head.suit && placed.card.rank == head.rank + 1
        });
        (completes, flips, builds_in_suit, keeps_run, !destination.is_empty(), mv.count)
    }

    /// Whether this move would leave a whole king-to-ace run of one suit at
    /// the destination's exposed end, ready to be removed.
    fn would_complete(&self, mv: Move) -> bool {
        if mv.count > 13 {
            return false;
        }
        let destination = &self.position.columns[mv.to];
        let needed = 13 - mv.count;
        if destination.len() < needed {
            return false;
        }
        let source = &self.position.columns[mv.from];
        let head = source[source.len() - mv.count].card;
        if head.rank as usize != mv.count {
            return false; // The run must end at the ace: head rank == its length.
        }
        destination[destination.len() - needed..]
            .iter()
            .enumerate()
            .all(|(i, placed)| placed.face_up && placed.card.suit == head.suit && placed.card.rank == 13 - i as u8)
    }
}

/// What the program remembers about one difficulty between runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DifficultyStats {
    pub played: u32,
    pub won: u32,
    /// The fastest win, in seconds; `None` until a game is won.
    pub best_seconds: Option<u32>,
    /// The highest winning score; `None` until a game is won.
    pub best_score: Option<i32>,
}

impl DifficultyStats {
    /// Wins as a whole percentage of games played; `None` before any game.
    pub fn win_percentage(&self) -> Option<u32> {
        (self.played > 0).then(|| (u64::from(self.won) * 100 / u64::from(self.played)) as u32)
    }
}

/// What the program remembers between runs, as plain data the caller supplies
/// results to and persists: games played and won at each difficulty, with
/// the best winning time and score. Serialised as tolerant `key = value`
/// text in the same spirit as the other games' settings files; reading never
/// fails, and what cannot be understood is left at its default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    pub one_suit: DifficultyStats,
    pub two_suits: DifficultyStats,
    pub four_suits: DifficultyStats,
}

impl Statistics {
    pub fn for_difficulty(&self, difficulty: Difficulty) -> &DifficultyStats {
        match difficulty {
            Difficulty::OneSuit => &self.one_suit,
            Difficulty::TwoSuits => &self.two_suits,
            Difficulty::FourSuits => &self.four_suits,
        }
    }

    fn for_difficulty_mut(&mut self, difficulty: Difficulty) -> &mut DifficultyStats {
        match difficulty {
            Difficulty::OneSuit => &mut self.one_suit,
            Difficulty::TwoSuits => &mut self.two_suits,
            Difficulty::FourSuits => &mut self.four_suits,
        }
    }

    /// Records a win at `difficulty` that took `seconds` and scored `score`.
    /// Only a faster time and a higher score replace the bests.
    pub fn record_win(&mut self, difficulty: Difficulty, seconds: u32, score: i32) {
        let stats = self.for_difficulty_mut(difficulty);
        stats.played = stats.played.saturating_add(1);
        stats.won = stats.won.saturating_add(1);
        if stats.best_seconds.is_none_or(|best| seconds < best) {
            stats.best_seconds = Some(seconds);
        }
        if stats.best_score.is_none_or(|best| score > best) {
            stats.best_score = Some(score);
        }
    }

    /// Records a loss (a game given up or abandoned for a new deal).
    pub fn record_loss(&mut self, difficulty: Difficulty) {
        let stats = self.for_difficulty_mut(difficulty);
        stats.played = stats.played.saturating_add(1);
    }

    /// Games played at every difficulty together.
    pub fn played(&self) -> u32 {
        Difficulty::ALL.into_iter().map(|d| self.for_difficulty(d).played).sum()
    }

    /// Games won at every difficulty together.
    pub fn won(&self) -> u32 {
        Difficulty::ALL.into_iter().map(|d| self.for_difficulty(d).won).sum()
    }

    /// Forgets everything, as the statistics dialog's reset would.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        let mut out = String::from("# Spider Solitaire statistics.\r\n");
        for difficulty in Difficulty::ALL {
            let stats = self.for_difficulty(difficulty);
            let key = difficulty.key();
            out.push_str(&format!("{key}_played = {}\r\n", stats.played));
            out.push_str(&format!("{key}_won = {}\r\n", stats.won));
            if let Some(seconds) = stats.best_seconds {
                out.push_str(&format!("{key}_best_seconds = {seconds}\r\n"));
            }
            if let Some(score) = stats.best_score {
                out.push_str(&format!("{key}_best_score = {score}\r\n"));
            }
        }
        out
    }

    /// Reads the file's text. Unknown or malformed lines are ignored, and a
    /// record claiming more wins than games is brought back inside what is
    /// possible.
    pub fn parse(text: &str) -> Self {
        let mut stats = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            for difficulty in Difficulty::ALL {
                let prefix = difficulty.key();
                let Some(field) = key.strip_prefix(prefix).and_then(|rest| rest.strip_prefix('_')) else {
                    continue;
                };
                let record = stats.for_difficulty_mut(difficulty);
                match field {
                    "played" => record.played = value.parse().unwrap_or(record.played),
                    "won" => record.won = value.parse().unwrap_or(record.won),
                    "best_seconds" => record.best_seconds = value.parse().ok().or(record.best_seconds),
                    "best_score" => record.best_score = value.parse().ok().or(record.best_score),
                    _ => {}
                }
            }
        }
        for difficulty in Difficulty::ALL {
            let record = stats.for_difficulty_mut(difficulty);
            record.won = record.won.min(record.played);
        }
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

    fn up(suit: Suit, rank: u8) -> PlacedCard {
        PlacedCard::up(card(suit, rank))
    }

    fn down(suit: Suit, rank: u8) -> PlacedCard {
        PlacedCard::down(card(suit, rank))
    }

    /// A board with nothing on it, for building positions card by card. The
    /// decks are not whole here, which the move rules do not care about.
    fn blank() -> Game {
        let mut game = Game::new(Difficulty::OneSuit, 1);
        game.position = Position::empty();
        game
    }

    /// A face-up king-to-`last` run of one suit, for completion tests.
    fn run(suit: Suit, last: u8) -> Vec<PlacedCard> {
        (last..=13).rev().map(|rank| up(suit, rank)).collect()
    }

    #[test]
    fn the_deal_is_six_six_six_six_then_fives_with_only_the_tops_up() {
        for difficulty in Difficulty::ALL {
            let game = Game::new(difficulty, 42);
            let sizes: Vec<usize> = game.columns().iter().map(Vec::len).collect();
            assert_eq!(sizes, [6, 6, 6, 6, 5, 5, 5, 5, 5, 5], "{difficulty:?}");
            for column in game.columns() {
                assert!(column[..column.len() - 1].iter().all(|placed| !placed.face_up), "{difficulty:?}");
                assert!(column.last().unwrap().face_up, "{difficulty:?}");
            }
            assert_eq!(game.stock().len(), 50);
            assert_eq!(game.stock_deals(), STOCK_DEALS);
            assert_eq!(game.completed_count(), 0);
            assert_eq!(game.moves(), 0);
            assert_eq!(game.score(), START_SCORE);
            assert!(!game.won() && !game.started() && !game.can_undo());
            // Both decks whole: every card of the difficulty's suits, the
            // right number of copies, and nothing else.
            let mut counts = [[0usize; 13]; 4];
            for placed in game.columns().iter().flatten() {
                counts[placed.card.suit as usize][placed.card.rank as usize - 1] += 1;
            }
            for card in game.stock() {
                counts[card.suit as usize][card.rank as usize - 1] += 1;
            }
            for suit in Suit::ALL {
                let want = if difficulty.suits().contains(&suit) { difficulty.copies() } else { 0 };
                assert!(counts[suit as usize].iter().all(|&held| held == want), "{difficulty:?} {suit:?}");
            }
            // The same seed deals the same game, every time.
            assert_eq!(Game::new(difficulty, 42), game);
        }
        assert_ne!(Game::new(Difficulty::FourSuits, 1), Game::new(Difficulty::FourSuits, 2));
        assert_eq!(Difficulty::from_suit_count(1), Some(Difficulty::OneSuit));
        assert_eq!(Difficulty::from_suit_count(2), Some(Difficulty::TwoSuits));
        assert_eq!(Difficulty::from_suit_count(4), Some(Difficulty::FourSuits));
        assert_eq!(Difficulty::from_suit_count(3), None);
    }

    #[test]
    fn any_suit_stacks_down_but_only_one_suit_moves_together() {
        let mut game = blank();
        game.position.columns[0] = vec![up(Spades, 8), up(Spades, 7)];
        game.position.columns[1] = vec![up(Hearts, 9)];
        game.position.columns[2] = vec![up(Hearts, 8), up(Spades, 7)];
        game.position.columns[3] = vec![up(Diamonds, 8)];
        // The spade pair is a movable sequence and lands on the heart nine:
        // stacking ignores suit.
        assert_eq!(game.movable_len(0, 0), 2);
        assert_eq!(game.movable_run(0), 2);
        assert!(game.can_move(Move::new(0, 1, 2)));
        // The mixed pair is not a sequence: only its top card may move, onto
        // the diamond eight.
        assert_eq!(game.movable_len(2, 0), 0);
        assert_eq!(game.movable_len(2, 1), 1);
        assert_eq!(game.movable_run(2), 1);
        assert!(!game.can_move(Move::new(2, 1, 2)));
        assert!(game.can_move(Move::new(2, 3, 1)));
        // Wrong rank, face-down cards and nonsense are refused, not panicked on.
        assert!(!game.can_move(Move::new(0, 3, 2)), "the eight does not sit on the eight");
        game.position.columns[4] = vec![down(Spades, 5)];
        assert_eq!(game.movable_len(4, 0), 0);
        assert!(!game.can_move(Move::new(4, 3, 1)));
        assert!(!game.can_move(Move::new(0, 1, 0)));
        assert!(!game.can_move(Move::new(0, 0, 1)));
        assert!(!game.can_move(Move::new(0, 99, 1)));
        assert!(!game.can_move(Move::new(99, 1, 1)));
        assert!(!game.apply(Move::new(2, 1, 2)));
        assert_eq!(game.moves(), 0);
        assert_eq!(game.score(), START_SCORE);
        // The move itself: a point off, the counter up, the clock started.
        assert!(game.apply(Move::new(0, 1, 2)));
        assert_eq!(game.columns()[1], [up(Hearts, 9), up(Spades, 8), up(Spades, 7)]);
        assert!(game.columns()[0].is_empty());
        assert_eq!(game.moves(), 1);
        assert_eq!(game.score(), START_SCORE - 1);
        assert!(game.started());
    }

    #[test]
    fn an_empty_column_takes_anything_and_uncovering_turns_a_card_up() {
        let mut game = blank();
        game.position.columns[0] = vec![down(Diamonds, 3), up(Clubs, 5), up(Clubs, 4)];
        // Column 1 stands empty: the club pair, no king needed, may go there.
        assert!(game.can_move(Move::new(0, 1, 2)));
        assert!(game.apply(Move::new(0, 1, 2)));
        assert_eq!(game.columns()[0], [up(Diamonds, 3)], "the uncovered card turned up");
        assert_eq!(game.columns()[1], [up(Clubs, 5), up(Clubs, 4)]);
        // A single card of any rank may fill an empty column too.
        assert!(game.can_move(Move::new(0, 2, 1)));
        // Legal moves offer the first empty column once, and never offer to
        // relocate a whole column into it.
        let moves = game.legal_moves();
        assert!(moves.iter().all(|mv| mv.to != 3), "only the first empty column: {moves:?}");
        assert!(!moves.contains(&Move::new(1, 2, 2)), "whole-column relocation is a no-op");
        assert!(moves.contains(&Move::new(1, 2, 1)), "the four alone may park there");
    }

    #[test]
    fn the_stock_deals_one_to_every_column_and_refuses_an_empty_one() {
        let mut game = blank();
        for column in 0..COLUMNS {
            game.position.columns[column] = vec![up(Spades, 13)];
        }
        game.position.stock = (0..10).map(|_| card(Hearts, 5)).collect();
        assert!(game.can_deal_stock());
        assert!(game.deal_stock());
        for column in game.columns() {
            assert_eq!(column.len(), 2);
            assert_eq!(column[1], up(Hearts, 5), "dealt face up");
        }
        assert_eq!(game.stock_deals(), 0);
        assert_eq!(game.moves(), 1, "a deal counts as a move");
        assert_eq!(game.score(), START_SCORE - 1);
        assert!(!game.deal_stock(), "nothing left to deal");
        // An empty column refuses the deal, and nothing changes.
        game.position.stock = (0..10).map(|_| card(Hearts, 5)).collect();
        game.position.columns[3].clear();
        assert!(!game.can_deal_stock());
        let before = game.clone();
        assert!(!game.deal_stock());
        assert_eq!(game, before);
        // Filling the column lets the deal through again.
        game.position.columns[3] = vec![up(Spades, 13)];
        assert!(game.deal_stock());
    }

    #[test]
    fn a_completed_king_to_ace_run_leaves_and_scores_a_hundred() {
        let mut game = blank();
        let mut column = vec![down(Diamonds, 5)];
        column.extend(run(Spades, 2));
        game.position.columns[0] = column;
        game.position.columns[1] = vec![up(Spades, 1)];
        assert!(game.apply(Move::new(1, 0, 1)));
        assert_eq!(game.completed(), [Spades]);
        assert_eq!(game.columns()[0], [up(Diamonds, 5)], "the run left and uncovered the five");
        assert!(game.columns()[1].is_empty());
        assert_eq!(game.score(), START_SCORE - 1 + SEQUENCE_POINTS);
        assert!(!game.won());
        // A mixed-suit king-to-ace pile is not a sequence and stays put.
        let mut game = blank();
        game.position.columns[0] = run(Spades, 3);
        game.position.columns[1] = vec![up(Hearts, 2)];
        game.position.columns[2] = vec![up(Spades, 1)];
        assert!(game.apply(Move::new(1, 0, 1)), "the heart two stacks on the spade three");
        assert!(game.apply(Move::new(2, 0, 1)), "the ace stacks on the two");
        assert_eq!(game.completed_count(), 0, "mixed suits never leave");
        assert_eq!(game.columns()[0].len(), 13);
    }

    #[test]
    fn a_stock_deal_can_complete_a_sequence() {
        let mut game = blank();
        game.position.columns[0] = run(Spades, 2);
        for column in 1..COLUMNS {
            game.position.columns[column] = vec![up(Hearts, 13)];
        }
        // The stock deals from its end onto column 0 first: the ace of spades
        // waits at the end, filler behind it for the other columns.
        game.position.stock = (0..9).map(|_| card(Hearts, 12)).collect();
        game.position.stock.push(card(Spades, 1));
        assert!(game.deal_stock());
        assert_eq!(game.completed(), [Spades]);
        assert!(game.columns()[0].is_empty());
        assert_eq!(game.score(), START_SCORE - 1 + SEQUENCE_POINTS);
    }

    #[test]
    fn undo_takes_back_moves_deals_and_removals() {
        let mut game = blank();
        let mut column = vec![down(Diamonds, 5)];
        column.extend(run(Spades, 2));
        game.position.columns[0] = column;
        for column in 2..COLUMNS {
            game.position.columns[column] = vec![up(Hearts, 13)];
        }
        game.position.columns[1] = vec![up(Spades, 1)];
        game.position.stock = (0..10).map(|_| card(Hearts, 12)).collect();
        let dealt = game.position.clone();
        assert!(!game.undo());
        // Complete the sequence, then deal the stock over the result.
        assert!(game.apply(Move::new(1, 0, 1)));
        assert_eq!(game.completed_count(), 1);
        game.position.columns[1] = vec![up(Hearts, 13)]; // (as if refilled; keeps the deal legal)
        assert!(game.deal_stock());
        assert_eq!(game.moves(), 2);
        assert_eq!(game.undo_depth(), 2);
        assert!(game.undo(), "the deal comes back");
        assert_eq!(game.stock_deals(), 1);
        assert_eq!(game.completed_count(), 1);
        assert!(game.undo(), "the removal comes back");
        assert_eq!(game.position, dealt);
        assert_eq!(game.moves(), 0);
        assert_eq!(game.score(), START_SCORE);
        assert!(!game.can_undo());
        assert!(!game.undo());
        // A new move after undoing starts a fresh branch.
        assert!(game.apply(Move::new(1, 0, 1)));
        assert_eq!(game.undo_depth(), 1);
    }

    #[test]
    fn the_eighth_sequence_wins_and_stops_the_clock() {
        let mut game = blank();
        game.position.completed = vec![Spades; SEQUENCES_TO_WIN - 1];
        game.position.columns[0] = run(Spades, 2);
        game.position.columns[1] = vec![up(Spades, 1)];
        assert!(!game.won());
        assert!(!game.advance_time(5), "the clock waits for the first move");
        assert!(game.apply(Move::new(1, 0, 1)));
        assert!(game.won());
        assert_eq!(game.completed_count(), SEQUENCES_TO_WIN);
        assert!(!game.is_stuck(), "a won game is not stuck");
        assert!(!game.advance_time(5), "the clock stops at the win");
        assert!(!game.can_deal_stock());
        // Undoing the winning card un-wins the game.
        assert!(game.undo());
        assert!(!game.won());
        assert_eq!(game.completed_count(), SEQUENCES_TO_WIN - 1);
    }

    #[test]
    fn the_clock_runs_from_the_first_move_and_undo_does_not_wind_it_back() {
        let mut game = blank();
        game.position.columns[0] = vec![up(Spades, 8)];
        game.position.columns[1] = vec![up(Hearts, 9)];
        assert!(!game.advance_time(10));
        assert!(game.apply(Move::new(0, 1, 1)));
        assert!(game.advance_time(30));
        assert_eq!(game.seconds(), 30);
        assert!(game.undo());
        assert_eq!(game.seconds(), 30);
        assert!(!game.advance_time(0));
    }

    #[test]
    fn the_hint_prefers_turning_a_card_up_and_building_in_suit() {
        let mut game = blank();
        game.position.columns[0] = vec![down(Diamonds, 3), up(Spades, 8), up(Spades, 7)];
        game.position.columns[1] = vec![up(Hearts, 9)];
        game.position.columns[2] = vec![up(Spades, 9)];
        // Both nines take the pair and turn the three up; the spade nine also
        // builds in suit, so it wins. The seven alone onto either eight-less
        // board is not on offer.
        assert_eq!(game.hint(), Some(Move::new(0, 2, 2)));
        // The double-click destination agrees.
        assert_eq!(game.best_destination(0, 2), Some(2));
        assert_eq!(game.best_destination(0, 1), Some(3), "the seven alone only fits an empty column");
        // Completing beats everything.
        let mut game = blank();
        game.position.columns[0] = run(Spades, 2);
        game.position.columns[1] = vec![down(Clubs, 4), up(Spades, 1)];
        game.position.columns[2] = vec![up(Hearts, 2)];
        assert_eq!(game.hint(), Some(Move::new(1, 0, 1)));
    }

    #[test]
    fn a_board_of_kings_is_stuck_unless_the_stock_can_deal() {
        let mut game = blank();
        for column in 0..COLUMNS {
            game.position.columns[column] = vec![up(Spades, 13)];
        }
        assert!(game.legal_moves().is_empty());
        assert_eq!(game.hint(), None);
        assert!(game.is_stuck());
        // With a deal waiting there is still something to do, though no move
        // for the hint to point at.
        game.position.stock = (0..10).map(|_| card(Hearts, 12)).collect();
        assert!(!game.is_stuck());
        assert!(game.has_moves());
        assert_eq!(game.hint(), None);
    }

    #[test]
    fn a_position_round_trips_and_a_broken_one_is_refused() {
        let game = Game::new(Difficulty::TwoSuits, 7);
        let rebuilt = Game::from_position(
            Difficulty::TwoSuits,
            game.columns().clone(),
            game.stock().to_vec(),
            game.completed().to_vec(),
        )
        .expect("a dealt position is both decks");
        assert_eq!(rebuilt.columns(), game.columns());
        assert_eq!(rebuilt.stock(), game.stock());
        // The same cards at the wrong difficulty are not both decks.
        assert!(Game::from_position(
            Difficulty::FourSuits,
            game.columns().clone(),
            game.stock().to_vec(),
            Vec::new(),
        )
        .is_none());
        // A duplicated card (and so a missing one) is refused.
        let mut columns = game.columns().clone();
        columns[0][0] = columns[1][0];
        assert!(Game::from_position(Difficulty::TwoSuits, columns, game.stock().to_vec(), Vec::new()).is_none());
        // A face-down card on top of face-up ones is refused.
        let mut columns = game.columns().clone();
        let top = columns[0].len() - 1;
        columns[0][top].face_up = false;
        assert!(Game::from_position(Difficulty::TwoSuits, columns, game.stock().to_vec(), Vec::new()).is_none());
        // A stock that is not whole deals is refused.
        let mut stock = game.stock().to_vec();
        stock.pop();
        assert!(Game::from_position(Difficulty::TwoSuits, game.columns().clone(), stock, Vec::new()).is_none());
    }

    #[test]
    fn statistics_record_results_per_difficulty_and_survive_their_text_form() {
        let mut stats = Statistics::default();
        assert_eq!(stats.for_difficulty(Difficulty::OneSuit).win_percentage(), None);
        stats.record_win(Difficulty::OneSuit, 300, 620);
        stats.record_win(Difficulty::OneSuit, 240, 580);
        stats.record_loss(Difficulty::OneSuit);
        stats.record_win(Difficulty::FourSuits, 900, 540);
        let easy = stats.for_difficulty(Difficulty::OneSuit);
        assert_eq!((easy.played, easy.won), (3, 2));
        assert_eq!(easy.best_seconds, Some(240), "only a faster win replaces the best");
        assert_eq!(easy.best_score, Some(620), "only a higher score replaces the best");
        assert_eq!(easy.win_percentage(), Some(66));
        assert_eq!(stats.played(), 4);
        assert_eq!(stats.won(), 3);
        let text = stats.to_text();
        assert_eq!(Statistics::parse(&text), stats);
        assert!(text.contains("one_suit_best_seconds = 240\r\n"), "{text}");
        assert!(text.contains("four_suits_best_score = 540\r\n"), "{text}");
        // No win yet at a difficulty: no best lines for it, read back as none.
        assert!(!text.contains("two_suits_best"), "{text}");
        // Garbage is ignored, and impossible records are clamped.
        assert_eq!(Statistics::parse(""), Statistics::default());
        assert_eq!(Statistics::parse("one_suit_played = soon\nnonsense\n"), Statistics::default());
        let clamped = Statistics::parse("two_suits_played = 2\ntwo_suits_won = 9\ntwo_suits_best_score = 501\n");
        assert_eq!(clamped.two_suits.won, 2);
        assert_eq!(clamped.two_suits.best_score, Some(501));
        stats.reset();
        assert_eq!(stats, Statistics::default());
    }
}

// ---------------------------------------------------------------------------
// The window: Spider Solitaire as a program of the classic looks (ME/XP to 7
// shipped it). It paints with Solitaire's card pictures
// (`crate::solitaire::art`, the same deck the classic games shared) on the
// green table, and turns clicks, drags and keys into the rules above. The
// Windows host (`programs/spider`) only opens it, feeds it the clock and
// keeps its settings file.
// ---------------------------------------------------------------------------

pub mod window {
    use super::{COLUMNS, Difficulty, Game, Move, SEQUENCES_TO_WIN, Statistics};
    use crate::fb::{Framebuffer, Icon, Rect};
    use crate::kit::{self, Button, Effect, Form, Key, Mods, Press};
    use crate::card_games::{Appearance, Background, DeckStyle};
    use crate::paint::{Mark, Menu, MenuEntry};
    use crate::solitaire::art;
    use crate::solitaire::game::Card;
    use crate::text::Fonts;
    use crate::theme::{Era, Theme, rgb};
    use crate::window::{self, ButtonLook, Frame, TitleButton, TitleLook};

    pub const TITLE: &str = "Spider Solitaire";
    pub const MENUS: [&str; 2] = ["&Game", "&Help"];

    /// The board: ten card columns with the classic spacing, a top row for
    /// the stock and the completed sequences, and the status line under it.
    /// Fixed size, as the classic program's window was.
    const BOARD: Rect = Rect::new(window::FRAME, window::CLIENT_Y_WITH_MENU, 780, 556);
    const STATUS_H: i32 = 18;
    pub const SIZE: (i32, i32) = (BOARD.w + 2 * window::FRAME, BOARD.bottom() + STATUS_H + window::FRAME);
    const FELT: u32 = 0xFF00_8000;
    /// The card back the stock shows, of the twelve the deck carries.
    const BACK: usize = 0;

    fn column_x(column: usize) -> i32 {
        BOARD.x + 8 + column as i32 * (art::WIDTH + 6)
    }

    fn top_y() -> i32 {
        BOARD.y + 8
    }

    fn columns_y() -> i32 {
        BOARD.y + 8 + art::HEIGHT + 14
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Command {
        NewGame,
        Difficulty(Difficulty),
        Undo,
        Hint,
        Statistics,
        Options,
        ChangeAppearance,
        Deck(DeckStyle),
        Background(Background),
        Sound,
        Exit,
        HelpTopics,
        About,
    }

    impl Command {
        fn label(self) -> &'static str {
            match self {
                Self::NewGame => "&New Game\tF2",
                Self::Difficulty(Difficulty::OneSuit) => "Difficulty: &1 Suit (Easy)",
                Self::Difficulty(Difficulty::TwoSuits) => "Difficulty: &2 Suits (Medium)",
                Self::Difficulty(Difficulty::FourSuits) => "Difficulty: &4 Suits (Hard)",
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
                Self::Sound => "S&ound",
                Self::Exit => "E&xit",
                Self::HelpTopics => "&Help Topics\tF1",
                Self::About => "&About Spider Solitaire",
            }
        }
    }

    const GAME_MENU: &[Option<Command>] = &[
        Some(Command::NewGame),
        None,
        Some(Command::Difficulty(Difficulty::OneSuit)),
        Some(Command::Difficulty(Difficulty::TwoSuits)),
        Some(Command::Difficulty(Difficulty::FourSuits)),
        None,
        Some(Command::Undo),
        Some(Command::Hint),
        None,
        Some(Command::Statistics),
        Some(Command::Sound),
        None,
        Some(Command::Exit),
    ];
    const VISTA_MENU: &[Option<Command>] = &[
        Some(Command::NewGame),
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
        None,
        Some(Command::Difficulty(Difficulty::OneSuit)),
        Some(Command::Difficulty(Difficulty::TwoSuits)),
        Some(Command::Difficulty(Difficulty::FourSuits)),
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

    /// The command a menu row runs (`None`: a separator or no such row), as
    /// the host's menu tracker reports the row the person chose.
    pub fn command_at(menu: usize, row: usize, vista7: bool) -> Option<Command> {
        entries(menu, vista7).get(row).copied().flatten()
    }

    /// The program's own sounds: short, soft synthesized tones (no Microsoft
    /// samples), gentle on purpose. The host plays them from memory.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Cue {
        Move,
        Deal,
        Complete,
        Refused,
        Win,
    }

    impl Cue {
        pub fn wave(self) -> &'static [u8] {
            static MOVE: [u8; 44 + 2205] = melody(&[(440, 60), (587, 40)]);
            static DEAL: [u8; 44 + 3306] = melody(&[(392, 50), (494, 50), (587, 50)]);
            static COMPLETE: [u8; 44 + 5511] = melody(&[(659, 70), (784, 70), (1047, 110)]);
            static REFUSED: [u8; 44 + 1985] = melody(&[(196, 90)]);
            static WIN: [u8; 44 + 11025] = melody(&[(523, 110), (659, 110), (784, 110), (1047, 170)]);
            match self {
                Self::Move => &MOVE,
                Self::Deal => &DEAL,
                Self::Complete => &COMPLETE,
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

    /// The program's own picture, drawn here (a spider on a card on the green
    /// table): 32×32, shrunk for 16. At most 16 colours, as the icon
    /// resource wants.
    pub fn program_icon(size: i32) -> Icon {
        let mut fb = Framebuffer::new(32, 32, 0);
        fb.fill(Rect::new(1, 1, 30, 30), FELT);
        fb.frame(Rect::new(1, 1, 30, 30), rgb(0x004000), rgb(0x004000));
        // The card: white with a black edge.
        fb.fill(Rect::new(8, 3, 16, 26), rgb(0xffffff));
        fb.frame(Rect::new(8, 3, 16, 26), rgb(0), rgb(0));
        // The spider: eight legs, a round body and a smaller head.
        for side in [-1, 1] {
            for leg in 0..4 {
                let hip_y = 13 + leg * 3;
                for t in 0..=6 {
                    let x = 16 + side * (2 + t);
                    let y = hip_y + (t * t) / 9 - leg;
                    fb.set(x, y, rgb(0));
                    fb.set(x, y + 1, rgb(0));
                }
            }
        }
        disc(&mut fb, 16, 18, 4, rgb(0));
        disc(&mut fb, 16, 12, 2, rgb(0));
        disc(&mut fb, 16, 18, 1, rgb(0xff0000));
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

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Overlay {
        Help,
        About,
        Statistics,
        Options,
        Appearance,
        Won,
    }

    struct Drag {
        from: usize,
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
                _ => None,
            }
        }
    }

    pub struct SpiderWindow {
        pub era: Era,
        pub game: Game,
        pub stats: Statistics,
        pub sound: bool,
        /// Vista/7 look: measured menu, appearance, Classic Felt.
        pub vista7: bool,
        pub appearance: Appearance,
        /// The difficulty the next new game is dealt at; the game on the
        /// board keeps its own until then.
        pub difficulty: Difficulty,
        menus: MenuBar,
        active: bool,
        pressed: Option<Part>,
        selected: Option<(usize, usize)>,
        drag: Option<Drag>,
        peek: Option<(usize, usize)>,
        /// The move the Hint command is pointing at, framed on the board
        /// until the player does something else.
        hint: Option<Move>,
        /// A one-line explanation (a refused deal, a hint with nowhere to
        /// point) shown in the status line until the next action.
        message: Option<String>,
        overlay: Option<Overlay>,
        /// This game's result is already in the statistics.
        recorded: bool,
        events: Vec<Event>,
        icon: Icon,
    }

    /// Where each card of a column sits, as offsets from the column's top:
    /// face-down cards show a sliver, face-up cards a readable strip, and a
    /// long column is squeezed so it still fits the board.
    fn column_offsets(game: &Game, column: usize) -> Vec<i32> {
        let cards = &game.columns()[column];
        let room = BOARD.bottom() - 8 - columns_y() - art::HEIGHT;
        let mut offsets = Vec::with_capacity(cards.len());
        let mut y = 0;
        for (index, placed) in cards.iter().enumerate() {
            offsets.push(y);
            if index + 1 < cards.len() {
                y += if placed.face_up { 24 } else { 10 };
            }
        }
        if y > room && y > 0 {
            for offset in &mut offsets {
                *offset = *offset * room / y;
            }
        }
        offsets
    }

    fn card_rect(game: &Game, column: usize, index: usize) -> Rect {
        let offsets = column_offsets(game, column);
        Rect::new(column_x(column), columns_y() + offsets.get(index).copied().unwrap_or(0), art::WIDTH, art::HEIGHT)
    }

    /// The stock's place in the top row, fanned a little to the right by the
    /// deals still waiting.
    fn stock_rect(game: &Game) -> Rect {
        let fan = game.stock_deals().saturating_sub(1) as i32 * 3;
        Rect::new(column_x(0), top_y(), art::WIDTH + fan, art::HEIGHT)
    }

    /// Where a completed sequence's king sits in the top row: the eight slots
    /// over columns 2 to 9.
    fn completed_rect(index: usize) -> Rect {
        Rect::new(column_x(2 + index), top_y(), art::WIDTH, art::HEIGHT)
    }

    /// The difficulty a settings file remembers, for the host to deal the
    /// first game at; one suit when the file says nothing usable.
    pub fn saved_difficulty(text: &str) -> Difficulty {
        parse_difficulty(text).unwrap_or_default()
    }

    fn parse_difficulty(text: &str) -> Option<Difficulty> {
        text.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            if key.trim() == "difficulty" {
                value.trim().parse::<u32>().ok().and_then(Difficulty::from_suit_count)
            } else {
                None
            }
        })
    }

    impl SpiderWindow {
        pub fn new(era: Era, game: Game, stats: Statistics, sound: bool) -> Self {
            let difficulty = game.difficulty();
            Self {
                era,
                game,
                stats,
                sound,
                vista7: false,
                appearance: Appearance::default(),
                difficulty,
                menus: MenuBar::default(),
                active: true,
                pressed: None,
                selected: None,
                drag: None,
                peek: None,
                hint: None,
                message: None,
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

        /// The settings file's text: the statistics, then the options. Lines
        /// of the person's own in `existing` are kept; ours are replaced.
        pub fn settings_merged_into(&self, existing: &str) -> String {
            const OURS: [&str; 14] = [
                "one_suit_played",
                "one_suit_won",
                "one_suit_best_seconds",
                "one_suit_best_score",
                "two_suits_played",
                "two_suits_won",
                "two_suits_best_seconds",
                "two_suits_best_score",
                "four_suits_played",
                "four_suits_won",
                "four_suits_best_seconds",
                "four_suits_best_score",
                "difficulty",
                "sound",
            ];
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
            out.push_str(&format!("difficulty = {}\r\n", self.difficulty.suit_count()));
            out.push_str(if self.sound { "sound = on\r\n" } else { "sound = off\r\n" });
            out.push_str(&self.appearance.to_text());
            out
        }

        /// Reads the settings file: statistics and options, defaults for the
        /// rest. The difficulty remembered is for the next new game; the
        /// game on the board is left as it is.
        pub fn apply_settings(&mut self, text: &str) {
            self.appearance.apply_text(text);
            self.stats = Statistics::parse(text);
            if let Some(difficulty) = parse_difficulty(text) {
                self.difficulty = difficulty;
            }
            for line in text.lines() {
                let Some((key, value)) = line.split_once('=') else { continue };
                match (key.trim(), value.trim()) {
                    ("sound", "off") => self.sound = false,
                    ("sound", "on") => self.sound = true,
                    _ => {}
                }
            }
        }

        /// A game given up counts as a loss, once, when the next one starts.
        fn abandon(&mut self) {
            if self.game.started() && !self.game.won() && !self.recorded {
                self.stats.record_loss(self.game.difficulty());
                self.events.push(Event::SettingsChanged);
            }
            self.recorded = false;
            self.selected = None;
            self.drag = None;
            self.peek = None;
            self.hint = None;
            self.message = None;
            self.overlay = None;
        }

        pub fn new_game(&mut self, seed: u64) {
            self.abandon();
            self.game = Game::new(self.difficulty, seed);
        }

        /// Changes the difficulty and deals a fresh game at it right away, as
        /// the classic options did; a game under way counts as given up.
        pub fn set_difficulty(&mut self, difficulty: Difficulty, seed: u64) {
            self.difficulty = difficulty;
            self.new_game(seed);
            self.events.push(Event::SettingsChanged);
        }

        pub fn undo(&mut self) -> bool {
            let done = self.game.undo();
            if done {
                self.selected = None;
                self.hint = None;
                self.message = None;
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

        /// After a move or deal the player made: a win is recorded once and
        /// celebrated, a completed sequence gets its own sound, and anything
        /// else the plain one.
        fn after_action(&mut self, cue: Cue, completed_before: usize) {
            self.hint = None;
            self.message = None;
            if self.game.won() {
                if !self.recorded {
                    self.stats.record_win(self.game.difficulty(), self.game.seconds(), self.game.score());
                    self.recorded = true;
                    self.events.push(Event::SettingsChanged);
                }
                self.overlay = Some(Overlay::Won);
                self.cue(Cue::Win);
            } else if self.game.completed_count() > completed_before {
                self.cue(Cue::Complete);
            } else {
                self.cue(cue);
            }
        }

        fn try_move(&mut self, from: usize, to: usize, count: usize) -> bool {
            let completed_before = self.game.completed_count();
            if !self.game.apply(Move::new(from, to, count)) {
                return false;
            }
            self.selected = None;
            self.after_action(Cue::Move, completed_before);
            true
        }

        /// Deals from the stock, or explains in the status line why not.
        fn deal_stock(&mut self) {
            let completed_before = self.game.completed_count();
            if self.game.deal_stock() {
                self.selected = None;
                self.after_action(Cue::Deal, completed_before);
            } else {
                self.message = Some(if self.game.stock_deals() == 0 {
                    "The stock is empty: no deals left.".to_string()
                } else if self.game.won() {
                    "You win! Press F2 for a new game.".to_string()
                } else {
                    "Fill every column before dealing from the stock.".to_string()
                });
                self.cue(Cue::Refused);
            }
        }

        /// Points at the best move, or says what to do instead.
        fn show_hint(&mut self) {
            match self.game.hint() {
                Some(mv) => {
                    self.hint = Some(mv);
                    self.selected = None;
                    self.message = None;
                }
                None if self.game.can_deal_stock() => {
                    self.hint = None;
                    self.message = Some("No move stands out: deal from the stock.".to_string());
                }
                None => {
                    self.hint = None;
                    self.message = Some("No moves left. Undo, or deal a new game.".to_string());
                    self.cue(Cue::Refused);
                }
            }
        }

        /// The column and card index at a point, topmost card first.
        fn card_at(&self, x: i32, y: i32) -> Option<(usize, usize)> {
            for column in 0..COLUMNS {
                let len = self.game.columns()[column].len();
                for index in (0..len).rev() {
                    if card_rect(&self.game, column, index).contains(x, y) {
                        return Some((column, index));
                    }
                }
            }
            None
        }

        /// The column a drop at (x, y) aims at: the column under the point
        /// anywhere in the columns area, empty slots included.
        fn column_at(&self, x: i32, y: i32) -> Option<usize> {
            if let Some((column, _)) = self.card_at(x, y) {
                return Some(column);
            }
            if y >= columns_y() && BOARD.contains(x, y) {
                let column = ((x - BOARD.x - 8) / (art::WIDTH + 6)).clamp(0, COLUMNS as i32 - 1);
                return Some(column as usize);
            }
            None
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
                            Command::Difficulty(difficulty) if *difficulty == self.difficulty => Some(Mark::Check),
                            _ => None,
                        },
                        ..MenuEntry::item(
                            if self.vista7 {
                                match cmd {
                                    Command::Difficulty(Difficulty::OneSuit) => "&Beginner (1 suit)",
                                    Command::Difficulty(Difficulty::TwoSuits) => "&Intermediate (2 suits)",
                                    Command::Difficulty(Difficulty::FourSuits) => "&Advanced (4 suits)",
                                    _ => cmd.label(),
                                }
                            } else {
                                cmd.label()
                            },
                            None,
                        )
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
        /// False: the host's turn (New Game and a difficulty change want a
        /// seed, Exit closes).
        pub fn command(&mut self, command: Command) -> bool {
            match command {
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
                Command::Sound => {
                    self.sound = !self.sound;
                    self.events.push(Event::SettingsChanged);
                }
                Command::HelpTopics => self.overlay = Some(Overlay::Help),
                Command::About => self.overlay = Some(Overlay::About),
                Command::NewGame | Command::Difficulty(_) | Command::Exit => return false,
            }
            true
        }

        fn status_message(&self) -> String {
            if self.game.won() {
                return "You win!".to_string();
            }
            if let Some(message) = &self.message {
                return message.clone();
            }
            if self.hint.is_some() {
                return "Hint: move the framed cards to the framed column.".to_string();
            }
            if self.game.is_stuck() {
                return "No moves left. Undo, or deal a new game.".to_string();
            }
            match self.selected {
                Some((_, 1)) => "Card selected: click where it goes.".to_string(),
                Some((_, n)) => format!("{n} cards selected: click where they go."),
                None => "Drag a sequence, or click it, then its column. Click the stock to deal.".to_string(),
            }
        }

        fn overlay_lines(&self, overlay: Overlay) -> (String, Vec<String>) {
            match overlay {
                Overlay::Help => (
                    "How to play Spider Solitaire".to_string(),
                    vec![
                        "Build sequences down from king to ace in one suit;".into(),
                        "a finished sequence leaves the board, and eight win.".into(),
                        "Any card may be laid on the card one rank above it,".into(),
                        "whatever the suits, but a sequence only moves together".into(),
                        "when it descends in a single suit. An empty column".into(),
                        "takes any card or sequence.".into(),
                        "".into(),
                        "Click the stock to deal a card onto every column;".into(),
                        "dealing is refused while a column stands empty.".into(),
                        "Drag cards, or click a sequence and then its column.".into(),
                        "Double-click sends a sequence to its obvious column.".into(),
                        "Hold the right button on a card to see it whole.".into(),
                        "F2 new game, Ctrl+Z undo, H hint, D deal.".into(),
                        "Score: 500 to start, -1 a move, +100 a sequence.".into(),
                    ],
                ),
                Overlay::About => (
                    "About Spider Solitaire".to_string(),
                    vec![
                        "Spider Solitaire for Bevel Frutivia.".into(),
                        "Recreated natively: the classic rules and scoring,".into(),
                        "with our own window and sounds.".into(),
                        "No Microsoft code or assets are used.".into(),
                    ],
                ),
                Overlay::Statistics => {
                    let mut lines = Vec::new();
                    for difficulty in Difficulty::ALL {
                        let s = self.stats.for_difficulty(difficulty);
                        let pct = s.win_percentage().map_or("-".to_string(), |p| format!("{p}%"));
                        let best = match (s.best_seconds, s.best_score) {
                            (Some(seconds), Some(score)) => format!("best {seconds} seconds, score {score}"),
                            _ => "no win yet".to_string(),
                        };
                        lines.push(format!(
                            "{}: {} played, {} won ({pct}), {best}",
                            difficulty.label(),
                            s.played,
                            s.won
                        ));
                    }
                    lines.push(format!("All difficulties: {} played, {} won", self.stats.played(), self.stats.won()));
                    ("Statistics".to_string(), lines)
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
                            "{} in {} moves and {} seconds, score {}.",
                            self.game.difficulty().label(),
                            self.game.moves(),
                            self.game.seconds(),
                            self.game.score()
                        ),
                        "Press F2 for a new game.".into(),
                    ],
                ),
            }
        }

        fn paint_overlay(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, overlay: Overlay) {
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
            let hint = "Click or press Esc to close";
            let x = box_rect.right() - 16 - fonts.regular.measure(hint);
            fonts.regular.draw(fb, x, box_rect.bottom() - 18, hint, c.shadow);
        }

        fn paint_board(&self, fb: &mut Framebuffer) {
            fb.fill(BOARD, if self.vista7 { self.appearance.background.color() } else { FELT });
            // The stock, fanned by the deals still waiting; an empty slot
            // when it is spent.
            let stock = stock_rect(&self.game);
            if self.game.stock_deals() == 0 {
                art::slot(fb, stock.x, stock.y, self.era, art::Slot::Empty);
            } else {
                for deal in 0..self.game.stock_deals() {
                    art::back(fb, stock.x + deal as i32 * 3, stock.y, self.era, BACK);
                }
            }
            // The completed sequences, each shown by its king.
            for index in 0..SEQUENCES_TO_WIN {
                let slot = completed_rect(index);
                match self.game.completed().get(index) {
                    Some(&suit) => art::face(fb, slot.x, slot.y, self.era, Card { suit, rank: 13 }, false),
                    None => art::slot(fb, slot.x, slot.y, self.era, art::Slot::Empty),
                }
            }
            let lifted: Option<(usize, usize)> = self.drag.as_ref().map(|d| (d.from, d.count));
            for column in 0..COLUMNS {
                let cards = &self.game.columns()[column];
                if cards.is_empty() {
                    art::slot(fb, column_x(column), columns_y(), self.era, art::Slot::Empty);
                    continue;
                }
                let hidden_from = match lifted {
                    Some((from, count)) if from == column => cards.len() - count,
                    _ => cards.len(),
                };
                for (index, placed) in cards.iter().enumerate().take(hidden_from) {
                    let r = card_rect(&self.game, column, index);
                    if placed.face_up {
                        let selected = self.drag.is_none()
                            && self.selected.is_some_and(|(c, n)| c == column && index >= cards.len() - n);
                        art::face(fb, r.x, r.y, self.era, placed.card, selected);
                    } else {
                        art::back(fb, r.x, r.y, self.era, BACK);
                    }
                }
            }
            if let Some((column, index)) = self.peek
                && let Some(placed) = self.game.columns()[column].get(index)
                && placed.face_up
            {
                let r = card_rect(&self.game, column, index);
                art::face(fb, r.x, r.y, self.era, placed.card, false);
            }
            // The hint's frames: the sequence to move and where it goes.
            if let Some(mv) = self.hint {
                let source_len = self.game.columns()[mv.from].len();
                if source_len >= mv.count && mv.count > 0 {
                    let first = card_rect(&self.game, mv.from, source_len - mv.count);
                    let last = card_rect(&self.game, mv.from, source_len - 1);
                    let frame = Rect::new(first.x - 2, first.y - 2, art::WIDTH + 4, last.bottom() - first.y + 4);
                    fb.frame(frame, rgb(0xffff00), rgb(0xffff00));
                    fb.frame(frame.inset(1, 1, 1, 1), rgb(0xffff00), rgb(0xffff00));
                }
                let dest_len = self.game.columns()[mv.to].len();
                let dest = if dest_len == 0 {
                    Rect::new(column_x(mv.to), columns_y(), art::WIDTH, art::HEIGHT)
                } else {
                    card_rect(&self.game, mv.to, dest_len - 1)
                };
                let frame = Rect::new(dest.x - 2, dest.y - 2, art::WIDTH + 4, art::HEIGHT + 4);
                fb.frame(frame, rgb(0x00ffff), rgb(0x00ffff));
                fb.frame(frame.inset(1, 1, 1, 1), rgb(0x00ffff), rgb(0x00ffff));
            }
            if let Some(drag) = &self.drag {
                let (x, y) = (drag.at.0 - drag.grip.0, drag.at.1 - drag.grip.1);
                let step = if drag.cards.len() > 1 {
                    (24).min((BOARD.bottom() - y - art::HEIGHT).max(0) / (drag.cards.len() as i32 - 1).max(1))
                } else {
                    24
                };
                for (i, card) in drag.cards.iter().enumerate() {
                    art::face(fb, x, y + i as i32 * step.max(8), self.era, *card, false);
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

    impl Form for SpiderWindow {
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
                "Score: {}   Moves: {}   Sequences: {}/{}   Time: {}:{:02}",
                self.game.score(),
                self.game.moves(),
                self.game.completed_count(),
                SEQUENCES_TO_WIN,
                self.game.seconds() / 60,
                self.game.seconds() % 60
            );
            let x = status.right() - 4 - fonts.regular.measure(&counters);
            fonts.regular.draw(fb, x, status.y + 3, &counters, c.text);
            if let Some(overlay) = self.overlay {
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
            if key == Key::Escape {
                if self.overlay.take().is_none() {
                    self.selected = None;
                    self.hint = None;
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
            if self.overlay.is_none() && !mods.ctrl {
                match key {
                    Key::Other(vk) if vk == u16::from(b'H') => self.show_hint(),
                    Key::Other(vk) if vk == u16::from(b'D') => self.deal_stock(),
                    _ => {}
                }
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
                self.overlay = None;
                return Press::Done;
            }
            match part {
                Some(Part::Board) => {
                    self.message = None;
                    self.hint = None;
                    if stock_rect(&self.game).contains(x, y) {
                        self.deal_stock();
                        return Press::Done;
                    }
                    let Some(column) = self.column_at(x, y) else {
                        self.selected = None;
                        return Press::Done;
                    };
                    // A click on another column while cards are selected
                    // puts them there.
                    if let Some((from, count)) = self.selected
                        && from != column
                    {
                        if self.try_move(from, column, count) {
                            return Press::Done;
                        }
                        self.cue(Cue::Refused);
                    }
                    let Some((grabbed, index)) = self.card_at(x, y) else {
                        self.selected = None;
                        return Press::Done;
                    };
                    let count = self.game.movable_len(grabbed, index);
                    if count == 0 {
                        self.selected = None;
                        return Press::Done;
                    }
                    self.hint = None;
                    let cards = &self.game.columns()[grabbed];
                    let lifted: Vec<Card> =
                        cards[cards.len() - count..].iter().map(|placed| placed.card).collect();
                    let origin = card_rect(&self.game, grabbed, cards.len() - count);
                    self.selected = Some((grabbed, count));
                    self.drag = Some(Drag {
                        from: grabbed,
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
            if self.overlay.is_some() || stock_rect(&self.game).contains(x, y) {
                return Some(Vec::new());
            }
            // The obvious destination: in suit if it can, else wherever it
            // fits, else an empty column.
            if let Some((column, index)) = self.card_at(x, y) {
                let count = self.game.movable_len(column, index);
                if count > 0
                    && let Some(to) = self.game.best_destination(column, count)
                {
                    self.drag = None;
                    self.try_move(column, to, count);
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
            match self.column_at(cx, cy) {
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
            if let Some((column, index)) = self.card_at(x, y) {
                self.peek = Some((column, index));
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

        fn window() -> SpiderWindow {
            SpiderWindow::new(Era::Win98, Game::new(Difficulty::OneSuit, 42), Statistics::default(), true)
        }

        fn fonts() -> (Font, Font) {
            (
                Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap(),
                Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap(),
            )
        }

        /// A seed whose opening position has a move to make, found by looking
        /// rather than by pinning one deal's cards.
        fn window_with_a_move() -> (SpiderWindow, Move) {
            for seed in 0..1000 {
                let game = Game::new(Difficulty::OneSuit, seed);
                if let Some(mv) = game.hint() {
                    return (SpiderWindow::new(Era::Win98, game, Statistics::default(), true), mv);
                }
            }
            panic!("no opening move in a thousand one-suit deals");
        }

        #[test]
        fn click_click_moves_a_sequence_and_undo_takes_it_back() {
            let (mut form, mv) = window_with_a_move();
            let mut input = Controller::default();
            let source_len = form.game.columns()[mv.from].len();
            let from = card_rect(&form.game, mv.from, source_len - mv.count);
            input.mouse_down(&mut form, from.x + 10, from.y + 5);
            input.mouse_up(&mut form, from.x + 10, from.y + 5);
            assert_eq!(form.selected, Some((mv.from, mv.count)));
            let dest_len = form.game.columns()[mv.to].len();
            let to = if dest_len == 0 {
                Rect::new(column_x(mv.to), columns_y(), art::WIDTH, art::HEIGHT)
            } else {
                card_rect(&form.game, mv.to, dest_len - 1)
            };
            input.mouse_down(&mut form, to.x + 10, to.y + 10);
            input.mouse_up(&mut form, to.x + 10, to.y + 10);
            assert_eq!(form.game.moves(), 1);
            assert_eq!(form.selected, None);
            assert!(form.undo());
            assert_eq!(form.game.moves(), 0);
            // Dragging the same sequence there works too.
            input.mouse_down(&mut form, from.x + 10, from.y + 5);
            input.mouse_move(&mut form, to.x + 10, to.y + 10);
            input.mouse_up(&mut form, to.x + 10, to.y + 10);
            assert_eq!(form.game.moves(), 1);
        }

        #[test]
        fn clicking_the_stock_deals_and_the_hint_frames_a_move() {
            let mut form = window();
            let mut input = Controller::default();
            assert_eq!(form.game.stock_deals(), super::super::STOCK_DEALS);
            let stock = stock_rect(&form.game);
            input.mouse_down(&mut form, stock.x + 10, stock.y + 10);
            input.mouse_up(&mut form, stock.x + 10, stock.y + 10);
            assert_eq!(form.game.moves(), 1);
            assert_eq!(form.game.stock_deals(), super::super::STOCK_DEALS - 1);
            for column in form.game.columns() {
                assert!(column.last().unwrap().face_up);
            }
            assert!(form.undo());
            assert_eq!(form.game.stock_deals(), super::super::STOCK_DEALS);
            // The Hint command frames the move the rules recommend, and the
            // next press clears the frame.
            let (mut form, mv) = window_with_a_move();
            assert!(form.command(Command::Hint));
            assert_eq!(form.hint, Some(mv));
            let mut input = Controller::default();
            input.mouse_down(&mut form, BOARD.x + 2, BOARD.bottom() - 2);
            input.mouse_up(&mut form, BOARD.x + 2, BOARD.bottom() - 2);
            assert_eq!(form.hint, None);
        }

        #[test]
        fn giving_up_counts_a_loss_and_settings_round_trip() {
            let (mut form, _) = window_with_a_move();
            // Deal from the stock so the game counts as started, then give it
            // up for a new one at another difficulty.
            form.deal_stock();
            assert_eq!(form.game.moves(), 1);
            form.set_difficulty(Difficulty::FourSuits, 7);
            assert_eq!(form.stats.one_suit.played, 1);
            assert_eq!(form.stats.one_suit.won, 0);
            assert_eq!(form.game.difficulty(), Difficulty::FourSuits);
            assert_eq!(form.difficulty, Difficulty::FourSuits);
            form.sound = false;
            let text = form.settings_merged_into("# mine\r\nnote = keep me\r\none_suit_played = 99\r\n");
            assert!(text.contains("note = keep me\r\n"), "{text}");
            assert!(text.contains("one_suit_played = 1\r\n"), "{text}");
            assert!(text.contains("difficulty = 4\r\n"), "{text}");
            let mut other = window();
            other.apply_settings(&text);
            assert_eq!(other.stats, form.stats);
            assert_eq!(other.difficulty, Difficulty::FourSuits);
            assert!(!other.sound);
            assert_eq!(saved_difficulty(&text), Difficulty::FourSuits);
            assert_eq!(saved_difficulty(""), Difficulty::OneSuit);
            assert_eq!(saved_difficulty("difficulty = 3\r\n"), Difficulty::OneSuit);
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
            assert_eq!(command_at(0, 1, false), None);
            assert_eq!(command_at(0, 2, false), Some(Command::Difficulty(Difficulty::OneSuit)));
            assert_eq!(command_at(1, 2, false), Some(Command::About));
            assert!(!form.command(Command::NewGame), "the host deals it");
            assert!(!form.command(Command::Difficulty(Difficulty::TwoSuits)), "the host deals it");
            assert!(form.command(Command::Statistics));
            assert_eq!(form.overlay, Some(Overlay::Statistics));
            for size in [16, 32, 48, 256] {
                let icon = program_icon(size);
                assert_eq!((icon.width, icon.height), (size, size));
                assert!(icon.pixels.iter().any(|&p| p >> 24 != 0));
            }
            // The icon stays inside the 16-colour resource's budget.
            let icon = program_icon(32);
            let mut colours: Vec<u32> = icon.pixels.clone();
            colours.sort_unstable();
            colours.dedup();
            assert!(colours.len() <= 16, "{} colours", colours.len());
            // The sounds are RIFF waves.
            for cue in [Cue::Move, Cue::Deal, Cue::Complete, Cue::Refused, Cue::Win] {
                assert_eq!(&cue.wave()[..4], b"RIFF");
            }
        }
    }
}
