//! Purble Place's three little games, as pure logic: Comfy Cakes (build the cake a
//! customer ordered, layer by layer, before the clock runs out), Purble Shop (guess
//! the hidden Purble's features from how many you got right, never which ones) and
//! Purble Pairs (the memory game: turn two cards, keep the pairs). The window that
//! paints them and feeds clicks back is [`window`] at the end of this file; the rules
//! above it know nothing about eras or pixels.
//!
//! The games are recreations of the classic Vista/7 children's program's behaviour,
//! written from how it played; the round little creatures and the cakes are drawn by
//! code in the window, and no Microsoft code or assets are used. Every game is dealt
//! from a seed the caller supplies, so the same seed always plays the same game and
//! tests stay honest.
//!
//! One rules choice worth knowing before painting a form on top of this: a level
//! decides how many attributes are in play (the easy games leave some out entirely),
//! and an attribute out of play is always its first option in both the order and the
//! player's answer, so it can never be the thing that differs. Feedback counts only
//! the attributes in play.

/// A small deterministic generator (splitmix64): the same seed always deals the same
/// orders, the same hidden Purble and the same shuffled cards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed ^ 0x9e37_79b9_7f4a_7c15 }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number from 0 to `n` (exclusive); 0 when `n` is 0.
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next_u64() % n as u64) as usize }
    }

    /// Shuffles in place, Fisher-Yates from the tail.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i + 1);
            items.swap(i, j);
        }
    }
}

/// How hard a game is. The level decides how many attributes are in play, how many
/// orders or guesses a round allows, and how big the Pairs grid is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    Easy,
    Medium,
    Hard,
}

impl Level {
    pub const ALL: [Self; 3] = [Self::Easy, Self::Medium, Self::Hard];

    /// The Vista/7 words (measured 2026-12-19).
    pub fn label(self) -> &'static str {
        match self {
            Self::Easy => "Beginner",
            Self::Medium => "Intermediate",
            Self::Hard => "Advanced",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Easy => 0,
            Self::Medium => 1,
            Self::Hard => 2,
        }
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Easy)
    }

    /// The settings file's word for the level.
    pub fn word(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Medium => "medium",
            Self::Hard => "hard",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "beginner" => Some(Self::Easy),
            "intermediate" => Some(Self::Medium),
            "advanced" => Some(Self::Hard),
            _ => Self::ALL.into_iter().find(|level| level.word() == word),
        }
    }
}

/// One of the three games on the home screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MiniGame {
    Cakes,
    Shop,
    Pairs,
}

impl MiniGame {
    pub const ALL: [Self; 3] = [Self::Cakes, Self::Shop, Self::Pairs];

    pub fn title(self) -> &'static str {
        match self {
            Self::Cakes => "Comfy Cakes",
            Self::Shop => "Purble Shop",
            Self::Pairs => "Purble Pairs",
        }
    }
}

// ---------------------------------------------------------------------------
// Comfy Cakes
// ---------------------------------------------------------------------------

/// The cake attributes, in the order they are chosen and listed: shape, batter,
/// frosting, filling, topping.
pub const CAKE_ATTRS: usize = 5;
pub const CAKE_ATTR_NAMES: [&str; CAKE_ATTRS] = ["Shape", "Batter", "Frosting", "Filling", "Topping"];
pub const CAKE_OPTIONS: [&[&str]; CAKE_ATTRS] = [
    &["Round", "Square", "Heart"],
    &["Vanilla", "Chocolate", "Strawberry", "Lemon"],
    &["White", "Pink", "Blue", "Mint"],
    &["None", "Jam", "Cream", "Caramel"],
    &["None", "Cherries", "Sprinkles", "Star"],
];

/// Whether a cake attribute is in play at a level: easy leaves the filling and the
/// topping out, medium adds the topping, hard plays with all five.
pub fn cake_attr_active(level: Level, attr: usize) -> bool {
    match level {
        Level::Easy => attr < 3,
        Level::Medium => attr != 3,
        Level::Hard => attr < CAKE_ATTRS,
    }
}

/// How many cake attributes are in play at a level.
pub fn cake_active_count(level: Level) -> usize {
    (0..CAKE_ATTRS).filter(|&attr| cake_attr_active(level, attr)).count()
}

/// One cake: an option index per attribute, in [`CAKE_ATTR_NAMES`] order. Attributes
/// out of play sit at option 0 ("None" where that is an option).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cake {
    pub parts: [u8; CAKE_ATTRS],
}

impl Cake {
    /// The option's name for one attribute ("?" for an attribute that does not exist).
    pub fn part_name(&self, attr: usize) -> &'static str {
        CAKE_OPTIONS
            .get(attr)
            .and_then(|options| options.get(self.parts[attr] as usize))
            .copied()
            .unwrap_or("?")
    }
}

/// Where a Comfy Cakes round stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CakesPhase {
    /// The order is on the counter and the clock is running.
    Building,
    /// The cake was delivered (or the clock ran out); the feedback is showing.
    Feedback,
    /// Every order in the round was served.
    RoundOver,
}

/// What delivering a cake earned, and how it differed from the order. Attributes out
/// of play always read as correct: they cannot differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delivery {
    pub correct: [bool; CAKE_ATTRS],
    pub points: i32,
    /// Every attribute in play matched the order.
    pub perfect: bool,
    /// The clock ran out, so the cake was never handed over and earned nothing.
    pub timed_out: bool,
}

/// One round of Comfy Cakes: a run of orders against the clock. Measured
/// 2026-12-19: a right cake earns +10/+50/+100 by level, a wrong one the
/// same taken away; 5/5/6 cakes a round, and losing 3/3/2 of them ends it.
#[derive(Clone, Debug)]
pub struct ComfyCakes {
    level: Level,
    rng: Rng,
    order: Cake,
    build: Cake,
    phase: CakesPhase,
    score: i32,
    lost: u32,
    served: u32,
    total: u32,
    streak: u32,
    perfects: u32,
    seconds_left: u32,
    last: Option<Delivery>,
}

impl ComfyCakes {
    pub fn new(level: Level, seed: u64) -> Self {
        let mut game = Self {
            level,
            rng: Rng::new(seed),
            order: Cake::default(),
            build: Cake::default(),
            phase: CakesPhase::Building,
            score: 0,
            lost: 0,
            served: 0,
            total: match level {
                Level::Easy | Level::Medium => 5,
                Level::Hard => 6,
            },
            streak: 0,
            perfects: 0,
            seconds_left: 0,
            last: None,
        };
        game.order = game.deal_order();
        game.seconds_left = game.seconds_per_order();
        game
    }

    pub fn level(&self) -> Level {
        self.level
    }
    pub fn phase(&self) -> CakesPhase {
        self.phase
    }
    /// The cake the customer asked for.
    pub fn order(&self) -> Cake {
        self.order
    }
    /// The cake on the player's counter.
    pub fn build(&self) -> Cake {
        self.build
    }
    pub fn score(&self) -> i32 {
        self.score
    }
    /// Cakes lost (wrong or beaten by the clock); 3/3/2 ends the round.
    pub fn lost(&self) -> u32 {
        self.lost
    }
    pub fn lost_limit(&self) -> u32 {
        match self.level {
            Level::Easy | Level::Medium => 3,
            Level::Hard => 2,
        }
    }
    /// Points a right cake earns (a wrong one loses the same).
    pub fn cake_points(&self) -> i32 {
        match self.level {
            Level::Easy => 10,
            Level::Medium => 50,
            Level::Hard => 100,
        }
    }
    /// Orders already delivered (or lost to the clock) in this round.
    pub fn served(&self) -> u32 {
        self.served
    }
    pub fn total_orders(&self) -> u32 {
        self.total
    }
    /// Perfect cakes in a row, reset by any cake that differs.
    pub fn streak(&self) -> u32 {
        self.streak
    }
    pub fn perfects(&self) -> u32 {
        self.perfects
    }
    pub fn seconds_left(&self) -> u32 {
        self.seconds_left
    }
    /// The clock each order starts with.
    pub fn seconds_per_order(&self) -> u32 {
        match self.level {
            Level::Easy => 60,
            Level::Medium => 45,
            Level::Hard => 30,
        }
    }
    /// The last delivery's feedback, while it is showing.
    pub fn last_delivery(&self) -> Option<Delivery> {
        self.last
    }

    fn deal_order(&mut self) -> Cake {
        let mut parts = [0u8; CAKE_ATTRS];
        for (attr, part) in parts.iter_mut().enumerate() {
            if cake_attr_active(self.level, attr) {
                *part = self.rng.below(CAKE_OPTIONS[attr].len()) as u8;
            }
        }
        Cake { parts }
    }

    /// Chooses one layer of the cake being built. Refused when the attribute is out
    /// of play at this level, the option does not exist, or no order is being built.
    pub fn set_build(&mut self, attr: usize, option: usize) -> bool {
        if self.phase != CakesPhase::Building
            || !cake_attr_active(self.level, attr)
            || option >= CAKE_OPTIONS[attr].len()
        {
            return false;
        }
        self.build.parts[attr] = option as u8;
        true
    }

    /// Hands the cake over and scores it against the order.
    pub fn deliver(&mut self) -> Option<Delivery> {
        self.finish_order(false)
    }

    fn finish_order(&mut self, timed_out: bool) -> Option<Delivery> {
        if self.phase != CakesPhase::Building {
            return None;
        }
        let mut correct = [true; CAKE_ATTRS];
        let mut matched = 0u32;
        for attr in 0..CAKE_ATTRS {
            if cake_attr_active(self.level, attr) {
                correct[attr] = self.build.parts[attr] == self.order.parts[attr];
                matched += u32::from(correct[attr]);
            }
        }
        let perfect = !timed_out && matched as usize == cake_active_count(self.level);
        let points = if perfect { self.cake_points() } else { -self.cake_points() };
        self.score = self.score.saturating_add(points);
        self.served += 1;
        if !perfect {
            self.lost += 1;
        }
        if perfect {
            self.streak += 1;
            self.perfects += 1;
        } else {
            self.streak = 0;
        }
        self.phase = CakesPhase::Feedback;
        let delivery = Delivery { correct, points, perfect, timed_out };
        self.last = Some(delivery);
        Some(delivery)
    }

    /// Moves on from the feedback to the next order, or ends the round when every
    /// order was served. False when no feedback is showing.
    pub fn next_order(&mut self) -> bool {
        if self.phase != CakesPhase::Feedback {
            return false;
        }
        self.last = None;
        if self.served >= self.total || self.lost >= self.lost_limit() {
            self.phase = CakesPhase::RoundOver;
        } else {
            self.order = self.deal_order();
            self.build = Cake::default();
            self.seconds_left = self.seconds_per_order();
            self.phase = CakesPhase::Building;
        }
        true
    }

    /// One second of the order clock; true when what shows changed. Running out
    /// finishes the order as a timeout, with the same feedback a delivery gets.
    pub fn tick_second(&mut self) -> bool {
        if self.phase != CakesPhase::Building {
            return false;
        }
        self.seconds_left = self.seconds_left.saturating_sub(1);
        if self.seconds_left == 0 {
            self.finish_order(true);
        }
        true
    }
}

// ---------------------------------------------------------------------------
// Purble Shop
// ---------------------------------------------------------------------------

/// The hidden Purble's features, in the order they are chosen and listed: colour,
/// eyes, nose, mouth, hat.
pub const SHOP_ATTRS: usize = 5;
pub const SHOP_ATTR_NAMES: [&str; SHOP_ATTRS] = ["Colour", "Eyes", "Nose", "Mouth", "Hat"];
pub const SHOP_OPTIONS: [&[&str]; SHOP_ATTRS] = [
    &["Purple", "Pink", "Blue", "Green", "Orange"],
    &["Round", "Happy", "Sleepy"],
    &["Button", "Pointy", "Round"],
    &["Smile", "Grin", "Ooh"],
    &["None", "Cap", "Bow", "Party"],
];

/// Whether a feature is in play at a level: Beginner hides a Purble with
/// three features, Intermediate four, Advanced all five (measured
/// 2026-12-19: 3/4/5 features and 3/4/5 colours).
pub fn shop_attr_active(level: Level, attr: usize) -> bool {
    attr < match level {
        Level::Easy => 3,
        Level::Medium => 4,
        Level::Hard => 5,
    }
}

/// How many colours the hidden Purble may wear at a level: 3, 4 or 5.
pub fn shop_color_count(level: Level) -> usize {
    match level {
        Level::Easy => 3,
        Level::Medium => 4,
        Level::Hard => 5,
    }
}

/// How many options of feature `attr` are in play at `level` (the colour
/// row is the one that grows).
pub fn shop_option_count(level: Level, attr: usize) -> usize {
    if attr == 0 { shop_color_count(level) } else { SHOP_OPTIONS[attr].len() }
}

/// How many features are in play at a level.
pub fn shop_active_count(level: Level) -> usize {
    (0..SHOP_ATTRS).filter(|&attr| shop_attr_active(level, attr)).count()
}

/// One Purble's look: an option index per feature, in [`SHOP_ATTR_NAMES`] order.
/// Features out of play sit at option 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub parts: [u8; SHOP_ATTRS],
}

impl Look {
    pub fn new(color: u8, eyes: u8, nose: u8, mouth: u8, hat: u8) -> Self {
        Self { parts: [color, eyes, nose, mouth, hat] }
    }

    /// The option's name for one feature ("?" for a feature that does not exist).
    pub fn part_name(&self, attr: usize) -> &'static str {
        SHOP_OPTIONS
            .get(attr)
            .and_then(|options| options.get(self.parts[attr] as usize))
            .copied()
            .unwrap_or("?")
    }

    /// How many features in play at `level` this look shares with `other`. This is
    /// the whole feedback Purble Shop gives: a count, never which ones.
    pub fn matching(&self, other: Look, level: Level) -> usize {
        (0..SHOP_ATTRS)
            .filter(|&attr| shop_attr_active(level, attr) && self.parts[attr] == other.parts[attr])
            .count()
    }
}

/// Where a Purble Shop game stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopPhase {
    Playing,
    Won,
    Lost,
}

/// What one guess earned. `correct` counts the features in play that match the
/// hidden Purble, without saying which; `points` is what the guess added
/// (colour 10, each other feature 5), on top of the 100 the game starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuessOutcome {
    pub correct: usize,
    pub won: bool,
    pub lost: bool,
    pub points: u32,
}

/// One game of Purble Shop: a Purble hidden behind the screen, a limited number of
/// guesses, and deduction from the counts. The secret is only revealed once the
/// game is over ([`PurbleShop::revealed`]).
#[derive(Clone, Debug)]
pub struct PurbleShop {
    level: Level,
    secret: Look,
    history: Vec<(Look, usize)>,
    phase: ShopPhase,
    score: u32,
}

impl PurbleShop {
    pub fn new(level: Level, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut parts = [0u8; SHOP_ATTRS];
        for (attr, part) in parts.iter_mut().enumerate() {
            if shop_attr_active(level, attr) {
                *part = rng.below(shop_option_count(level, attr)) as u8;
            }
        }
        Self { level, secret: Look { parts }, history: Vec::new(), phase: ShopPhase::Playing, score: 100 }
    }

    pub fn level(&self) -> Level {
        self.level
    }
    pub fn phase(&self) -> ShopPhase {
        self.phase
    }
    pub fn score(&self) -> u32 {
        self.score
    }
    /// Guesses made so far, each with how many features it got right.
    pub fn history(&self) -> &[(Look, usize)] {
        &self.history
    }
    /// Guesses the level allows in all (measured 2026-12-19:
    /// Intermediate 7, Advanced 13, Beginner no limit in the data).
    pub fn guesses_allowed(&self) -> usize {
        match self.level {
            Level::Easy => usize::MAX,
            Level::Medium => 7,
            Level::Hard => 13,
        }
    }
    pub fn guesses_left(&self) -> usize {
        self.guesses_allowed().saturating_sub(self.history.len())
    }
    /// The hidden Purble, once the game is over; `None` while it is still hidden.
    pub fn revealed(&self) -> Option<Look> {
        (self.phase != ShopPhase::Playing).then_some(self.secret)
    }

    /// Makes a guess. Features out of play are ignored (read as option 0), so a
    /// guess built for a harder level cannot be punished for its hat on easy.
    /// `None` when the game is already over.
    pub fn guess(&mut self, look: Look) -> Option<GuessOutcome> {
        if self.phase != ShopPhase::Playing {
            return None;
        }
        let mut look = look;
        for attr in 0..SHOP_ATTRS {
            if !shop_attr_active(self.level, attr) || look.parts[attr] as usize >= shop_option_count(self.level, attr) {
                look.parts[attr] = 0;
            }
        }
        let correct = look.matching(self.secret, self.level);
        self.history.push((look, correct));
        let won = correct == shop_active_count(self.level);
        let lost = !won && self.guesses_left() == 0;
        // Points per guess (measured 2026-12-19: 10 and 5 for colour and
        // feature; the data's own names for which is which diverge, so
        // colour 10 / feature 5 is our reading, to confirm by playing).
        let points = (0..SHOP_ATTRS)
            .filter(|&attr| shop_attr_active(self.level, attr) && look.parts[attr] == self.secret.parts[attr])
            .map(|attr| if attr == 0 { 10 } else { 5 })
            .sum::<u32>();
        self.score = self.score.saturating_add(points);
        if won {
            self.phase = ShopPhase::Won;
        } else if lost {
            self.phase = ShopPhase::Lost;
        }
        Some(GuessOutcome { correct, won, lost, points })
    }
}

// ---------------------------------------------------------------------------
// Purble Pairs
// ---------------------------------------------------------------------------

/// The card faces there are to draw: nine little Purble looks and nine little cakes,
/// numbered 0 to this. The window turns a number into a picture; two cards match
/// exactly when their numbers agree.
pub const PAIRS_MOTIFS: u8 = 32;
/// The free centre card of the Beginner 5x5 board.
pub const PAIRS_FREE: u8 = u8::MAX;

/// What turning a card did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlipOutcome {
    /// Nothing: no such card, a pair already kept, or the card already face up.
    Ignored,
    /// The first card of a try is face up, waiting for its partner.
    First,
    /// The second card matched: the pair stays face up for good.
    Match,
    /// The second card differed. Both stay showing until the next card is turned,
    /// so there is time to memorise them; that next turn puts them back first.
    Miss,
}

/// One game of Purble Pairs: a grid of face-down cards in pairs. A match
/// earns 10 points (measured 2026-12-19, every card type alike).
#[derive(Clone, Debug)]
pub struct PurblePairs {
    level: Level,
    cols: usize,
    rows: usize,
    cards: Vec<u8>,
    matched: Vec<bool>,
    /// The first card of the try in progress.
    open: Option<usize>,
    /// A missed pair still showing, put back by the next turn.
    pending: Option<(usize, usize)>,
    tries: u32,
    pairs_found: usize,
    seconds: u32,
    started: bool,
    /// Seconds of Sneak Peek left (every card showing).
    peek_seconds: u32,
    peeks_used: u32,
}

impl PurblePairs {
    pub fn new(level: Level, seed: u64) -> Self {
        // Measured 2026-12-19: Beginner 5x5, Intermediate 6x6,
        // Advanced 8x8. The odd 5x5 board's centre card is free.
        let (cols, rows) = match level {
            Level::Easy => (5, 5),
            Level::Medium => (6, 6),
            Level::Hard => (8, 8),
        };
        let pairs = cols * rows / 2;
        let mut rng = Rng::new(seed);
        let mut motifs: Vec<u8> = (0..PAIRS_MOTIFS).collect();
        rng.shuffle(&mut motifs);
        let mut cards: Vec<u8> = motifs[..pairs].iter().flat_map(|&motif| [motif, motif]).collect();
        rng.shuffle(&mut cards);
        if cols * rows % 2 == 1 {
            cards.insert(cards.len() / 2, PAIRS_FREE);
        }
        let mut matched = vec![false; cards.len()];
        if let Some(centre) = cards.iter().position(|&card| card == PAIRS_FREE) {
            matched[centre] = true;
        }
        Self {
            level,
            cols,
            rows,
            matched,
            cards,
            open: None,
            pending: None,
            tries: 0,
            pairs_found: 0,
            seconds: 0,
            started: false,
            peek_seconds: 0,
            peeks_used: 0,
        }
    }

    pub fn level(&self) -> Level {
        self.level
    }
    pub fn cols(&self) -> usize {
        self.cols
    }
    pub fn rows(&self) -> usize {
        self.rows
    }
    /// The card faces in reading order, row by row. A form paints a card's face
    /// only while [`PurblePairs::is_face_up`] says so.
    pub fn cards(&self) -> &[u8] {
        &self.cards
    }
    pub fn is_matched(&self, index: usize) -> bool {
        self.matched.get(index).copied().unwrap_or(false)
    }
    /// Whether a card shows its face: kept in a pair, the open card of a try, or
    /// one of a missed pair still showing.
    pub fn is_face_up(&self, index: usize) -> bool {
        self.peeking()
            || self.is_matched(index)
            || self.open == Some(index)
            || self.pending.is_some_and(|(a, b)| a == index || b == index)
    }
    /// Tries made: pairs of cards turned over, matched or not.
    pub fn tries(&self) -> u32 {
        self.tries
    }
    pub fn pairs_found(&self) -> usize {
        self.pairs_found
    }
    pub fn pairs_total(&self) -> usize {
        self.cards.iter().filter(|&&card| card != PAIRS_FREE).count() / 2
    }
    /// Sneak Peek: every card shows for three seconds, once a game.
    /// False when already used or won.
    pub fn sneak_peek(&mut self) -> bool {
        if self.peeks_used > 0 || self.won() {
            return false;
        }
        self.peeks_used += 1;
        self.peek_seconds = 3;
        self.started = true;
        true
    }
    pub fn peeking(&self) -> bool {
        self.peek_seconds > 0
    }
    pub fn peeks_used(&self) -> u32 {
        self.peeks_used
    }
    pub fn seconds(&self) -> u32 {
        self.seconds
    }
    /// Whether the clock is running: from the first card turned until the win.
    pub fn started(&self) -> bool {
        self.started
    }
    pub fn won(&self) -> bool {
        self.pairs_found == self.pairs_total()
    }
    pub fn score(&self) -> u32 {
        self.pairs_found as u32 * 10
    }

    /// Turns a card over. See [`FlipOutcome`] for what each answer means.
    pub fn flip(&mut self, index: usize) -> FlipOutcome {
        if index >= self.cards.len() || self.is_matched(index) || self.open == Some(index) {
            return FlipOutcome::Ignored;
        }
        // A missed pair still showing goes back down before the new card turns;
        // turning one of that pair itself is the natural way to start again.
        self.pending = None;
        self.started = true;
        match self.open.take() {
            None => {
                self.open = Some(index);
                FlipOutcome::First
            }
            Some(first) => {
                self.tries += 1;
                if self.cards[first] == self.cards[index] {
                    self.matched[first] = true;
                    self.matched[index] = true;
                    self.pairs_found += 1;
                    FlipOutcome::Match
                } else {
                    self.pending = Some((first, index));
                    FlipOutcome::Miss
                }
            }
        }
    }

    /// One second of the game clock; true when it changed.
    pub fn tick_second(&mut self) -> bool {
        if self.peek_seconds > 0 {
            self.peek_seconds -= 1;
            if self.started && !self.won() {
                self.seconds = self.seconds.saturating_add(1);
            }
            return true;
        }
        if !self.started || self.won() {
            return false;
        }
        self.seconds = self.seconds.saturating_add(1);
        true
    }
}

/// The Comfy Cakes ranks, by best score (names measured 2026-12-19).
pub fn cakes_rank(best_score: u32) -> &'static str {
    match best_score {
        0..=99 => "Kitchen Trainee",
        100..=249 => "Apprentice Baker",
        250..=449 => "Baker",
        450..=699 => "Baker Supreme",
        _ => "Master Chef",
    }
}

/// The Purble Shop ranks, by best score (names measured 2026-12-19).
pub fn shop_rank(best_score: u32) -> &'static str {
    match best_score {
        0..=49 => "Junior Detective",
        50..=99 => "Detective",
        100..=149 => "Senior Detective",
        150..=199 => "Champion of Logic",
        _ => "Purble Master",
    }
}

/// The Purble Pairs rank, by best score (our ladder in the same spirit;
/// the notes name ranks only for Shop and Cakes).
pub fn pairs_rank(best_score: u32) -> &'static str {
    match best_score {
        0..=199 => "Card Turner",
        200..=499 => "Pair Finder",
        500..=999 => "Memory Maker",
        1000..=1999 => "Pair Master",
        _ => "Purble Pairs Champion",
    }
}

/// A game's rank from its best score at any level.
pub fn rank_for(game: MiniGame, best_score: u32) -> &'static str {
    match game {
        MiniGame::Cakes => cakes_rank(best_score),
        MiniGame::Shop => shop_rank(best_score),
        MiniGame::Pairs => pairs_rank(best_score),
    }
}

// ---------------------------------------------------------------------------
// Statistics
// ---------------------------------------------------------------------------

/// What the program remembers between runs, as plain data the caller supplies
/// results to and persists: games played (and won, where winning is a thing) and
/// the best score at each level, per game. Serialised as tolerant `key = value`
/// text in the same spirit as the other games' settings files; reading never
/// fails, and what cannot be understood is left at its default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    pub cakes_played: u32,
    pub cakes_best: [u32; 3],
    pub shop_played: u32,
    pub shop_won: u32,
    pub shop_best: [u32; 3],
    pub pairs_played: u32,
    pub pairs_won: u32,
    pub pairs_best: [u32; 3],
}

impl Statistics {
    /// Records a finished Comfy Cakes round. Only a better score replaces the best.
    pub fn record_cakes(&mut self, level: Level, score: u32) {
        self.cakes_played = self.cakes_played.saturating_add(1);
        let best = &mut self.cakes_best[level.index()];
        *best = (*best).max(score);
    }

    /// Records a finished Purble Shop game, won or lost.
    pub fn record_shop(&mut self, level: Level, won: bool, score: u32) {
        self.shop_played = self.shop_played.saturating_add(1);
        if won {
            self.shop_won = self.shop_won.saturating_add(1);
            let best = &mut self.shop_best[level.index()];
            *best = (*best).max(score);
        }
    }

    /// Records a finished Purble Pairs game. Pairs is only ever finished by
    /// winning it, but the record keeps the same shape as the shop's.
    pub fn record_pairs(&mut self, level: Level, won: bool, score: u32) {
        self.pairs_played = self.pairs_played.saturating_add(1);
        if won {
            self.pairs_won = self.pairs_won.saturating_add(1);
            let best = &mut self.pairs_best[level.index()];
            *best = (*best).max(score);
        }
    }

    /// The best score remembered for a game at a level.
    pub fn best(&self, game: MiniGame, level: Level) -> u32 {
        match game {
            MiniGame::Cakes => self.cakes_best[level.index()],
            MiniGame::Shop => self.shop_best[level.index()],
            MiniGame::Pairs => self.pairs_best[level.index()],
        }
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        let mut out = String::from("# Purble Place statistics.\r\n");
        out.push_str(&format!("cakes_played = {}\r\n", self.cakes_played));
        for level in Level::ALL {
            out.push_str(&format!("cakes_best_{} = {}\r\n", level.word(), self.cakes_best[level.index()]));
        }
        out.push_str(&format!("shop_played = {}\r\n", self.shop_played));
        out.push_str(&format!("shop_won = {}\r\n", self.shop_won));
        for level in Level::ALL {
            out.push_str(&format!("shop_best_{} = {}\r\n", level.word(), self.shop_best[level.index()]));
        }
        out.push_str(&format!("pairs_played = {}\r\n", self.pairs_played));
        out.push_str(&format!("pairs_won = {}\r\n", self.pairs_won));
        for level in Level::ALL {
            out.push_str(&format!("pairs_best_{} = {}\r\n", level.word(), self.pairs_best[level.index()]));
        }
        out
    }

    /// Reads the file's text. Unknown or malformed lines are ignored, and a record
    /// claiming more wins than games is brought back inside what is possible.
    pub fn parse(text: &str) -> Self {
        let mut stats = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            let Ok(number) = value.parse::<u32>() else { continue };
            match key {
                "cakes_played" => stats.cakes_played = number,
                "shop_played" => stats.shop_played = number,
                "shop_won" => stats.shop_won = number,
                "pairs_played" => stats.pairs_played = number,
                "pairs_won" => stats.pairs_won = number,
                _ => {
                    for level in Level::ALL {
                        let word = level.word();
                        if key == format!("cakes_best_{word}") {
                            stats.cakes_best[level.index()] = number;
                        } else if key == format!("shop_best_{word}") {
                            stats.shop_best[level.index()] = number;
                        } else if key == format!("pairs_best_{word}") {
                            stats.pairs_best[level.index()] = number;
                        }
                    }
                }
            }
        }
        stats.shop_won = stats.shop_won.min(stats.shop_played);
        stats.pairs_won = stats.pairs_won.min(stats.pairs_played);
        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds exactly the ordered cake, through the public choosing API.
    fn build_the_order(game: &mut ComfyCakes) {
        let order = game.order();
        for attr in 0..CAKE_ATTRS {
            if cake_attr_active(game.level(), attr) {
                assert!(game.set_build(attr, order.parts[attr] as usize));
            }
        }
        assert_eq!(game.build(), order);
    }

    #[test]
    fn a_perfect_cake_scores_the_measured_points() {
        let mut game = ComfyCakes::new(Level::Easy, 42);
        assert_eq!(game.total_orders(), 5);
        assert_eq!(game.seconds_left(), 60);
        // The filling and topping are out of play on easy.
        assert!(!game.set_build(3, 1));
        assert!(!game.set_build(4, 1));
        assert!(!game.set_build(0, 99));
        build_the_order(&mut game);
        for _ in 0..10 {
            assert!(game.tick_second());
        }
        let delivery = game.deliver().unwrap();
        assert!(delivery.perfect && !delivery.timed_out);
        assert_eq!(delivery.correct, [true; CAKE_ATTRS]);
        assert_eq!(delivery.points, 10, "Beginner right cake +10");
        assert_eq!(game.score(), 10);
        assert_eq!(game.streak(), 1);
        assert_eq!(game.phase(), CakesPhase::Feedback);
        // No second delivery, and the clock stands still during feedback.
        assert!(game.deliver().is_none());
        assert!(!game.tick_second());
        assert!(game.next_order());
        assert_eq!(game.phase(), CakesPhase::Building);
        assert_eq!(game.seconds_left(), 60);
        assert_eq!(game.build(), Cake::default());
    }

    #[test]
    fn a_cake_that_differs_shows_which_layers_and_loses_the_points() {
        let mut game = ComfyCakes::new(Level::Hard, 7);
        let order = game.order();
        // Match everything except the shape and the topping.
        for attr in 0..CAKE_ATTRS {
            let wanted = order.parts[attr] as usize;
            let chosen = if attr == 0 || attr == 4 {
                (wanted + 1) % CAKE_OPTIONS[attr].len()
            } else {
                wanted
            };
            assert!(game.set_build(attr, chosen));
        }
        let delivery = game.deliver().unwrap();
        assert!(!delivery.perfect);
        assert_eq!(delivery.correct, [false, true, true, true, false]);
        assert_eq!(delivery.points, -100, "Advanced wrong cake -100");
        assert_eq!(game.lost(), 1);
        assert_eq!(game.streak(), 0);
        assert_eq!(game.perfects(), 0);
    }

    #[test]
    fn the_clock_beating_an_order_scores_nothing_and_the_round_ends() {
        let mut game = ComfyCakes::new(Level::Easy, 3);
        build_the_order(&mut game);
        for _ in 0..60 {
            game.tick_second();
        }
        assert_eq!(game.phase(), CakesPhase::Feedback);
        let delivery = game.last_delivery().unwrap();
        assert!(delivery.timed_out && !delivery.perfect);
        assert_eq!(delivery.points, -10, "a lost cake loses the points too");
        assert_eq!(game.score(), -10);
        assert_eq!(game.lost(), 1);
        // Serve the rest of the round perfectly; it ends after the fifth order.
        while game.phase() != CakesPhase::RoundOver {
            assert!(game.next_order());
            if game.phase() == CakesPhase::Building {
                build_the_order(&mut game);
                assert!(game.deliver().unwrap().perfect);
            }
        }
        assert_eq!(game.served(), 5);
        assert_eq!(game.perfects(), 4);
        assert_eq!(game.score(), -10 + 4 * 10);
        assert!(!game.next_order());
    }

    #[test]
    fn the_same_seed_deals_the_same_orders() {
        let mut a = ComfyCakes::new(Level::Medium, 99);
        let mut b = ComfyCakes::new(Level::Medium, 99);
        for _ in 0..5 {
            assert_eq!(a.order(), b.order());
            // Medium plays the topping but not the filling.
            assert_eq!(a.order().parts[3], 0);
            a.deliver();
            b.deliver();
            a.next_order();
            b.next_order();
        }
        assert_eq!(a.phase(), CakesPhase::RoundOver);
    }

    #[test]
    fn shop_counts_the_matching_features_without_naming_them() {
        let mut game = PurbleShop::new(Level::Hard, 1234);
        assert_eq!(game.guesses_allowed(), 13, "Advanced guesses measured");
        assert_eq!(game.score(), 100, "Shop starts at 100");
        assert!(game.revealed().is_none());
        // Guess the secret with exactly two features changed.
        let secret = game.secret;
        let mut guess = secret;
        guess.parts[0] = (guess.parts[0] + 1) % SHOP_OPTIONS[0].len() as u8;
        guess.parts[4] = (guess.parts[4] + 1) % SHOP_OPTIONS[4].len() as u8;
        let outcome = game.guess(guess).unwrap();
        assert_eq!(outcome.correct, 3);
        assert!(!outcome.won && !outcome.lost);
        assert_eq!(outcome.points, 15, "three features at 5, colour wrong");
        assert_eq!(game.guesses_left(), 12);
        assert_eq!(game.history(), &[(guess, 3)]);
        // The exact look wins: colour 10 plus four features at 5.
        let outcome = game.guess(secret).unwrap();
        assert_eq!(outcome.correct, 5);
        assert!(outcome.won);
        assert_eq!(outcome.points, 30);
        assert_eq!(game.score(), 100 + 15 + 30);
        assert_eq!(game.phase(), ShopPhase::Won);
        assert_eq!(game.revealed(), Some(secret));
        assert!(game.guess(secret).is_none());
    }

    #[test]
    fn shop_easy_ignores_the_hat_and_running_out_of_guesses_loses() {
        let mut game = PurbleShop::new(Level::Easy, 5);
        assert_eq!(game.guesses_allowed(), usize::MAX, "Beginner has no limit in the data");
        assert_eq!(PurbleShop::new(Level::Medium, 5).guesses_allowed(), 7);
        assert_eq!(game.secret.parts[4], 0);
        // A guess that is right in the three features in play wins whatever
        // mouth and hat it wears: Beginner guesses 3 features, 3 colours.
        let mut guess = game.secret;
        guess.parts[3] = 2;
        guess.parts[4] = 3;
        let outcome = game.guess(guess).unwrap();
        assert!(outcome.won);
        assert_eq!(outcome.correct, 3);
        assert_eq!(game.history()[0].0.parts[4], 0);

        // Guessing the same wrong look until the guesses run out loses, and the
        // secret comes out from behind the screen.
        let mut game = PurbleShop::new(Level::Hard, 5);
        let mut wrong = game.secret;
        wrong.parts[1] = (wrong.parts[1] + 1) % SHOP_OPTIONS[1].len() as u8;
        for turn in 0..13 {
            let outcome = game.guess(wrong).unwrap();
            assert_eq!(outcome.correct, 4);
            assert_eq!(outcome.lost, turn == 12);
        }
        assert_eq!(game.phase(), ShopPhase::Lost);
        assert_eq!(game.guesses_left(), 0);
        assert_eq!(game.score(), 100 + 13 * 25, "colour and three features each guess");
        assert!(game.revealed().is_some());
        assert!(game.guess(wrong).is_none());
    }

    #[test]
    fn pairs_deals_each_face_twice_and_keeps_matched_pairs() {
        let mut game = PurblePairs::new(Level::Easy, 2024);
        assert_eq!((game.cols(), game.rows()), (5, 5), "Beginner Pairs is 5x5");
        assert_eq!(game.pairs_total(), 12);
        assert_eq!(game.cards()[12], PAIRS_FREE, "the centre card is free");
        assert!(game.is_matched(12) && game.is_face_up(12));
        let mut counts = [0usize; PAIRS_MOTIFS as usize];
        for &motif in game.cards() {
            if motif != PAIRS_FREE {
                counts[motif as usize] += 1;
            }
        }
        assert!(counts.iter().all(|&count| count == 0 || count == 2));
        assert_eq!(counts.iter().filter(|&&count| count == 2).count(), 12);

        // Turn a card, turn it again (ignored), then find its partner.
        let first = 0;
        let partner = (1..game.cards().len()).find(|&i| game.cards()[i] == game.cards()[first]).unwrap();
        assert_eq!(game.flip(first), FlipOutcome::First);
        assert!(game.is_face_up(first));
        assert_eq!(game.flip(first), FlipOutcome::Ignored);
        assert_eq!(game.flip(999), FlipOutcome::Ignored);
        assert_eq!(game.tries(), 0);
        assert_eq!(game.flip(partner), FlipOutcome::Match);
        assert_eq!(game.tries(), 1);
        assert_eq!(game.pairs_found(), 1);
        assert!(game.is_matched(first) && game.is_face_up(partner));
        assert_eq!(game.flip(first), FlipOutcome::Ignored);
        assert_eq!(game.score(), 10, "a match is 10 points");
    }

    #[test]
    fn pairs_a_miss_stays_showing_until_the_next_turn_and_the_game_can_be_won() {
        let mut game = PurblePairs::new(Level::Medium, 77);
        assert_eq!((game.cols(), game.rows()), (6, 6), "Intermediate Pairs is 6x6");
        let a = 0;
        let b = (1..game.cards().len()).find(|&i| game.cards()[i] != game.cards()[a]).unwrap();
        assert_eq!(game.flip(a), FlipOutcome::First);
        assert_eq!(game.flip(b), FlipOutcome::Miss);
        assert!(game.is_face_up(a) && game.is_face_up(b));
        assert_eq!(game.tries(), 1);
        // The next turn puts the missed pair back before showing the new card.
        let c = (0..game.cards().len()).find(|&i| i != a && i != b).unwrap();
        assert_eq!(game.flip(c), FlipOutcome::First);
        assert!(!game.is_face_up(a) && !game.is_face_up(b) && game.is_face_up(c));
        // Finish the try with c's partner, then clear the board pair by pair.
        let partner = (0..game.cards().len()).find(|&i| i != c && game.cards()[i] == game.cards()[c]).unwrap();
        assert_eq!(game.flip(partner), FlipOutcome::Match);
        for motif in 0..PAIRS_MOTIFS {
            let spots: Vec<usize> =
                (0..game.cards().len()).filter(|&i| game.cards()[i] == motif && !game.is_matched(i)).collect();
            if spots.len() == 2 {
                assert_eq!(game.flip(spots[0]), FlipOutcome::First);
                assert_eq!(game.flip(spots[1]), FlipOutcome::Match);
            }
        }
        assert!(game.won());
        assert_eq!(game.pairs_found(), 18);
        assert_eq!(game.tries(), 19);
        // The clock ran from the first turn; it stops at the win.
        assert!(game.started());
        let seconds = game.seconds();
        assert!(!game.tick_second());
        assert_eq!(game.seconds(), seconds);
        assert_eq!(game.score(), 180, "18 matches at 10");
    }

    #[test]
    fn measured_levels_shop_sizes_ranks_and_sneak_peek() {
        assert_eq!(Level::Easy.label(), "Beginner");
        assert_eq!(Level::Medium.label(), "Intermediate");
        assert_eq!(Level::Hard.label(), "Advanced");
        for (level, features, colors) in [(Level::Easy, 3, 3), (Level::Medium, 4, 4), (Level::Hard, 5, 5)] {
            assert_eq!(shop_active_count(level), features);
            assert_eq!(shop_color_count(level), colors);
            let game = PurbleShop::new(level, 9);
            assert!((game.secret.parts[0] as usize) < colors);
        }
        let advanced = PurblePairs::new(Level::Hard, 3);
        assert_eq!((advanced.cols(), advanced.rows(), advanced.pairs_total()), (8, 8, 32));
        assert_eq!(cakes_rank(0), "Kitchen Trainee");
        assert_eq!(cakes_rank(10_000), "Master Chef");
        assert_eq!(shop_rank(0), "Junior Detective");
        assert_eq!(shop_rank(10_000), "Purble Master");
        let mut pairs = PurblePairs::new(Level::Easy, 11);
        assert!(pairs.sneak_peek());
        assert!(pairs.is_face_up(0) && pairs.peeking());
        assert!(!pairs.sneak_peek(), "once a game");
        for _ in 0..3 {
            assert!(pairs.tick_second());
        }
        assert!(!pairs.peeking());
    }

    #[test]
    fn statistics_round_trip_through_their_text() {
        let mut stats = Statistics::default();
        stats.record_cakes(Level::Easy, 640);
        stats.record_cakes(Level::Easy, 300);
        stats.record_cakes(Level::Hard, 900);
        stats.record_shop(Level::Medium, true, 175);
        stats.record_shop(Level::Medium, false, 0);
        stats.record_pairs(Level::Hard, true, 1200);
        assert_eq!(stats.cakes_played, 3);
        assert_eq!(stats.best(MiniGame::Cakes, Level::Easy), 640);
        assert_eq!(stats.best(MiniGame::Shop, Level::Medium), 175);
        assert_eq!(stats.best(MiniGame::Pairs, Level::Hard), 1200);
        let text = stats.to_text();
        assert_eq!(Statistics::parse(&text), stats);
        // Rubbish is ignored, and impossible win counts are pulled back.
        let parsed = Statistics::parse("shop_played = 2\r\nshop_won = 9\r\nnonsense\r\ncakes_best_easy = x\r\n");
        assert_eq!(parsed.shop_played, 2);
        assert_eq!(parsed.shop_won, 2);
        assert_eq!(parsed.cakes_best[0], 0);
        assert_eq!(Statistics::parse(""), Statistics::default());
    }
}

pub mod window {
    use super::{
        CAKE_ATTRS, CAKE_ATTR_NAMES, CAKE_OPTIONS, CakesPhase, ComfyCakes, FlipOutcome, Level, Look, MiniGame,
        PAIRS_FREE, PurblePairs, PurbleShop, Rng, SHOP_ATTRS, SHOP_ATTR_NAMES, SHOP_OPTIONS, ShopPhase,
        Statistics, cake_attr_active, rank_for, shop_attr_active, shop_option_count,
    };
    use crate::fb::{Framebuffer, Icon, Rect};
    use crate::kit::{self, Button, Effect, Form, Key, Mods, Press};
    use crate::paint::{Mark, Menu, MenuEntry};
    use crate::text::Fonts;
    use crate::theme::{Era, Theme, rgb};
    use crate::window::{self, ButtonLook, Frame, TitleButton, TitleLook};

    pub const TITLE: &str = "Purble Place";
    pub const MENUS: [&str; 2] = ["&Game", "&Help"];

    /// The play area and the status line under it. Fixed size, as the classic
    /// program's window was; every screen (home and the three games) fits it.
    const BOARD: Rect = Rect::new(window::FRAME, window::CLIENT_Y_WITH_MENU, 640, 440);
    const STATUS_H: i32 = 18;
    pub const SIZE: (i32, i32) = (BOARD.w + 2 * window::FRAME, BOARD.bottom() + STATUS_H + window::FRAME);

    // The room's colours: a warm cream wall, white panels and plum writing, all
    // drawn here. Nothing is sampled from the original program.
    const WALL: u32 = 0xFFFB_F0D2;
    const PANEL: u32 = 0xFFFF_FDF4;
    const INK: u32 = 0xFF4A_3060;
    const INK_SOFT: u32 = 0xFF7A_6390;
    const GOOD: u32 = 0xFF2E_8B3A;
    const BAD: u32 = 0xFFC2_2E4A;
    const GOLD: u32 = 0xFFF2_B705;

    /// A Purble's colours: body, its darker outline shade, and the pale belly.
    /// The shop guesses among the first four; Pairs deals from all six.
    const PURBLE_COLORS: [(u32, u32, u32); 6] = [
        (0xFF8F_6FD8, 0xFF5E_439E, 0xFFCD_BCF2), // purple
        (0xFFF2_8BB4, 0xFFB8_4A7D, 0xFFFF_D3E4), // pink
        (0xFF5A_A7E8, 0xFF2F_6DB3, 0xFFBF_E0FA), // blue
        (0xFF6F_C46A, 0xFF3F_8A3C, 0xFFCD_EEC9), // green
        (0xFFF5_9A4E, 0xFFBF_6A24, 0xFFFF_DCB8), // orange
        (0xFF3F_BFAE, 0xFF1F_8577, 0xFFB8_EFE7), // teal
    ];

    const BATTER_COLORS: [u32; 4] = [0xFFF6_D98A, 0xFF7A_4A2B, 0xFFF6_A8C1, 0xFFF9_E784];
    const FROSTING_COLORS: [u32; 4] = [0xFFFF_FFFF, 0xFFFF_8FB8, 0xFF7E_C3F2, 0xFF9F_E8C0];
    const FILLING_COLORS: [u32; 4] = [0x0000_0000, 0xFFC2_2E4A, 0xFFFF_F3D6, 0xFFC9_7E35];

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Command {
        NewGame,
        MainMenu,
        Hint,
        Statistics,
        Options,
        LevelEasy,
        LevelMedium,
        LevelHard,
        Sound,
        Exit,
        HelpTopics,
        About,
    }

    impl Command {
        fn label(self) -> &'static str {
            match self {
                Self::NewGame => "&New Game\tF2",
                Self::MainMenu => "&Main Menu\tF3",
                Self::Hint => "&Hint\tH",
                Self::Statistics => "S&tatistics\tF4",
                Self::Options => "&Options\tF5",
                Self::LevelEasy => "&Beginner",
                Self::LevelMedium => "&Intermediate",
                Self::LevelHard => "&Advanced",
                Self::Sound => "&Sound",
                Self::Exit => "E&xit",
                Self::HelpTopics => "&Help Topics\tF1",
                Self::About => "&About Purble Place",
            }
        }

        fn level(self) -> Option<Level> {
            match self {
                Self::LevelEasy => Some(Level::Easy),
                Self::LevelMedium => Some(Level::Medium),
                Self::LevelHard => Some(Level::Hard),
                _ => None,
            }
        }
    }

    const GAME_MENU: &[Option<Command>] = &[
        Some(Command::NewGame),
        Some(Command::MainMenu),
        Some(Command::Hint),
        Some(Command::Statistics),
        Some(Command::Options),
        None,
        Some(Command::LevelEasy),
        Some(Command::LevelMedium),
        Some(Command::LevelHard),
        None,
        Some(Command::Sound),
        None,
        Some(Command::Exit),
    ];
    const HELP_MENU: &[Option<Command>] = &[Some(Command::HelpTopics), None, Some(Command::About)];

    fn entries(menu: usize) -> &'static [Option<Command>] {
        match menu {
            0 => GAME_MENU,
            1 => HELP_MENU,
            _ => &[],
        }
    }

    /// The command a menu row runs (`None`: a separator or no such row), as the
    /// host's menu tracker reports the row the person chose.
    pub fn command_at(menu: usize, row: usize) -> Option<Command> {
        entries(menu).get(row).copied().flatten()
    }

    /// The program's own sounds: short, soft synthesized tones (no Microsoft
    /// samples), gentle on purpose. The host plays them from memory.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Cue {
        Click,
        Flip,
        Good,
        Bad,
        Win,
    }

    impl Cue {
        pub fn wave(self) -> &'static [u8] {
            static CLICK: [u8; 44 + 1103] = melody(&[(880, 50)]);
            static FLIP: [u8; 44 + 1764] = melody(&[(587, 40), (784, 40)]);
            static GOOD: [u8; 44 + 3308] = melody(&[(659, 70), (880, 80)]);
            static BAD: [u8; 44 + 2646] = melody(&[(330, 90), (262, 30)]);
            static WIN: [u8; 44 + 13230] = melody(&[(523, 110), (659, 110), (784, 110), (1047, 110), (1319, 160)]);
            match self {
                Self::Click => &CLICK,
                Self::Flip => &FLIP,
                Self::Good => &GOOD,
                Self::Bad => &BAD,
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
                let phase = (s as u64 * freq as u64 * 1000 / rate as u64 % 1000) as u32;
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

    // -- Drawing by code ----------------------------------------------------
    // Every picture in this window is built from these few shapes: discs,
    // ellipses, triangles, arcs and stars. No bitmaps, nothing sampled.

    fn ellipse(fb: &mut Framebuffer, cx: i32, cy: i32, rx: i32, ry: i32, color: u32) {
        ellipse_rows(fb, cx, cy, rx, ry, cy - ry, cy + ry, color);
    }

    /// The rows of an ellipse between `top` and `bottom` (for domes and caps).
    fn ellipse_rows(fb: &mut Framebuffer, cx: i32, cy: i32, rx: i32, ry: i32, top: i32, bottom: i32, color: u32) {
        if rx <= 0 || ry <= 0 {
            return;
        }
        for y in top.max(cy - ry)..=bottom.min(cy + ry) {
            let dy = (y - cy) as f32 / ry as f32;
            let half = (rx as f32 * (1.0 - dy * dy).max(0.0).sqrt()) as i32;
            fb.hline(cx - half, y, 2 * half + 1, color);
        }
    }

    fn disc(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, color: u32) {
        ellipse(fb, cx, cy, r, r, color);
    }

    fn triangle(fb: &mut Framebuffer, a: (i32, i32), b: (i32, i32), c: (i32, i32), color: u32) {
        let top = a.1.min(b.1).min(c.1);
        let bottom = a.1.max(b.1).max(c.1);
        let left = a.0.min(b.0).min(c.0);
        let right = a.0.max(b.0).max(c.0);
        let edge = |p: (i32, i32), q: (i32, i32), x: i32, y: i32| {
            (x - p.0) as i64 * (q.1 - p.1) as i64 - (y - p.1) as i64 * (q.0 - p.0) as i64
        };
        for y in top..=bottom {
            for x in left..=right {
                let (d1, d2, d3) = (edge(a, b, x, y), edge(b, c, x, y), edge(c, a, x, y));
                if (d1 >= 0 && d2 >= 0 && d3 >= 0) || (d1 <= 0 && d2 <= 0 && d3 <= 0) {
                    fb.set(x, y, color);
                }
            }
        }
    }

    /// A thick line, stamped with little discs along its length.
    fn line(fb: &mut Framebuffer, from: (i32, i32), to: (i32, i32), thick: i32, color: u32) {
        let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs()).max(1);
        for i in 0..=steps {
            let x = from.0 + (to.0 - from.0) * i / steps;
            let y = from.1 + (to.1 - from.1) * i / steps;
            disc(fb, x, y, thick.max(0), color);
        }
    }

    /// An arc of radius `r`, in degrees with y growing downward: 0 is to the
    /// right, 90 straight down (a smile), 270 straight up (a happy eye).
    fn arc(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, from_deg: i32, to_deg: i32, thick: i32, color: u32) {
        let mut deg = from_deg;
        while deg <= to_deg {
            let rad = (deg as f32).to_radians();
            let x = cx + (r as f32 * rad.cos()) as i32;
            let y = cy + (r as f32 * rad.sin()) as i32;
            disc(fb, x, y, thick.max(0), color);
            deg += 4;
        }
    }

    fn star(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, color: u32) {
        let point = |i: i32, radius: i32| {
            let rad = ((i * 36 - 90) as f32).to_radians();
            (cx + (radius as f32 * rad.cos()) as i32, cy + (radius as f32 * rad.sin()) as i32)
        };
        for i in 0..10 {
            let (outer, inner) =
                if i % 2 == 0 { (point(i, r), point(i + 1, r / 2)) } else { (point(i, r / 2), point(i + 1, r)) };
            triangle(fb, (cx, cy), outer, inner, color);
        }
    }

    fn heart(fb: &mut Framebuffer, cx: i32, cy: i32, w: i32, h: i32, color: u32) {
        disc(fb, cx - w / 4, cy - h / 4, w / 4, color);
        disc(fb, cx + w / 4, cy - h / 4, w / 4, color);
        triangle(fb, (cx - w / 2, cy - h / 6), (cx + w / 2, cy - h / 6), (cx, cy + h / 2), color);
    }

    /// A white panel with a soft plum edge, the room's furniture.
    fn panel(fb: &mut Framebuffer, rect: Rect, edge: u32) {
        fb.fill(rect, PANEL);
        fb.frame(rect, edge, edge);
        fb.frame(rect.inset(1, 1, 1, 1), rgb(0xf3e2b8), rgb(0xf3e2b8));
    }

    fn centered(font: &crate::text::Font, fb: &mut Framebuffer, cx: i32, y: i32, text: &str, color: u32) {
        font.draw(fb, cx - font.measure(text) / 2, y, text, color);
    }

    /// One of our round little creatures, centred at (cx, cy) with body radius
    /// `r`, wearing the given look. Drawn the same at every size, from the big
    /// preview down to the guess history's miniatures.
    fn draw_purble(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, look: Look) {
        let (body, dark, belly) = PURBLE_COLORS[look.parts[0] as usize % PURBLE_COLORS.len()];
        let ink = rgb(0x2e1a3e);
        // Feet and arms first, so the body overlaps them.
        for side in [-1, 1] {
            ellipse(fb, cx + side * r / 2, cy + r * 15 / 16, (r / 3).max(2), (r / 6).max(1), dark);
            ellipse(fb, cx + side * r * 15 / 16, cy + r / 4, (r / 4).max(2), (r / 2).max(2), body);
        }
        ellipse(fb, cx, cy, r + 2, r * 15 / 16 + 2, dark);
        ellipse(fb, cx, cy, r, r * 15 / 16, body);
        ellipse(fb, cx, cy + r * 7 / 16, r * 9 / 16, r * 7 / 16, belly);
        // Cheeks.
        for side in [-1, 1] {
            ellipse(fb, cx + side * r * 5 / 8, cy - r / 16, (r / 6).max(1), (r / 9).max(1), rgb(0xf7b1c8));
        }
        let face_y = cy - r * 5 / 16;
        let eye_dx = r * 3 / 8;
        let thick = (r / 14).max(1);
        for side in [-1, 1] {
            let ex = cx + side * eye_dx;
            match look.parts[1] {
                1 => arc(fb, ex, face_y + r / 12, (r / 5).max(2), 180, 360, thick, ink),
                2 => {
                    disc(fb, ex, face_y, (r / 5).max(2), rgb(0xffffff));
                    disc(fb, ex, face_y + r / 10, (r / 9).max(1), ink);
                    ellipse_rows(fb, ex, face_y, (r / 5).max(2), (r / 5).max(2), face_y - r / 5, face_y - 1, body);
                    fb.hline(ex - r / 5, face_y, 2 * (r / 5) + 1, ink);
                }
                _ => {
                    disc(fb, ex, face_y, (r / 5).max(2), rgb(0xffffff));
                    disc(fb, ex, face_y + 1, (r / 10).max(1), ink);
                    disc(fb, ex - r / 16, face_y - r / 16, (r / 24).max(1), rgb(0xffffff));
                }
            }
        }
        let nose_y = face_y + r * 5 / 16;
        match look.parts[2] {
            1 => triangle(
                fb,
                (cx - r / 7, nose_y - r / 10),
                (cx + r / 7, nose_y - r / 10),
                (cx, nose_y + r / 6),
                rgb(0xd96a8a),
            ),
            2 => {
                disc(fb, cx, nose_y, (r / 6).max(2), rgb(0xd96a8a));
                for side in [-1, 1] {
                    disc(fb, cx + side * r / 16, nose_y + 1, (r / 32).max(1), ink);
                }
            }
            _ => ellipse(fb, cx, nose_y, (r / 7).max(1), (r / 10).max(1), rgb(0xd96a8a)),
        }
        let mouth_y = nose_y + r * 5 / 16;
        match look.parts[3] {
            1 => {
                ellipse(fb, cx, mouth_y, (r / 3).max(2), (r / 5).max(2), rgb(0xffffff));
                ellipse_rows(fb, cx, mouth_y, (r / 3).max(2), (r / 5).max(2), mouth_y - r / 5, mouth_y - 1, body);
                arc(fb, cx, mouth_y - r / 16, (r / 3).max(2), 15, 165, thick, ink);
                fb.hline(cx - r / 3, mouth_y, 2 * (r / 3) + 1, ink);
            }
            2 => ellipse(fb, cx, mouth_y + r / 16, (r / 8).max(1), (r / 6).max(1), ink),
            _ => arc(fb, cx, mouth_y - r / 8, (r / 4).max(2), 20, 160, thick, ink),
        }
        // Whatever sits on top.
        match look.parts[4] {
            1 => {
                let cap_y = cy - r * 3 / 4;
                ellipse_rows(fb, cx, cap_y, r * 3 / 4, r * 7 / 16, cap_y - r * 7 / 16, cap_y, rgb(0xe05252));
                ellipse(fb, cx + r * 9 / 16, cy - r * 3 / 4, r * 7 / 16, (r / 8).max(1), rgb(0xb83a3a));
                disc(fb, cx, cy - r * 3 / 4 - r * 7 / 16, (r / 10).max(1), rgb(0xb83a3a));
            }
            2 => {
                let (bx, by) = (cx + r * 9 / 16, cy - r * 13 / 16);
                triangle(fb, (bx, by), (bx - r * 7 / 16, by - r / 4), (bx - r * 7 / 16, by + r / 4), rgb(0xe05252));
                triangle(fb, (bx, by), (bx + r * 7 / 16, by - r / 4), (bx + r * 7 / 16, by + r / 4), rgb(0xe05252));
                disc(fb, bx, by, (r / 8).max(1), rgb(0xb83a3a));
            }
            3 => {
                let base = cy - r * 13 / 16;
                triangle(fb, (cx - r * 7 / 16, base), (cx + r * 7 / 16, base), (cx, cy - r * 25 / 16), rgb(0x5aa7e8));
                line(fb, (cx - r / 4, cy - r * 17 / 16), (cx + r / 4, cy - r * 17 / 16), thick, GOLD);
                line(fb, (cx - r / 8, cy - r * 21 / 16), (cx + r / 8, cy - r * 21 / 16), thick, rgb(0xf28bb4));
                disc(fb, cx, cy - r * 25 / 16, (r / 7).max(1), GOLD);
            }
            _ => {
                for dx in [-r / 5, 0, r / 5] {
                    ellipse(fb, cx + dx, cy - r * 15 / 16, (r / 7).max(1), (r / 5).max(1), dark);
                }
            }
        }
    }

    /// A cake on its plate, centred at `cx` with the plate at `base_y` and the
    /// cake about `w` wide. Shape, batter, frosting, filling stripe and topping
    /// all show, so the order and the player's cake can be compared at a glance.
    fn draw_cake(fb: &mut Framebuffer, cx: i32, base_y: i32, w: i32, cake: super::Cake) {
        let batter = BATTER_COLORS[cake.parts[1] as usize % BATTER_COLORS.len()];
        let frosting = FROSTING_COLORS[cake.parts[2] as usize % FROSTING_COLORS.len()];
        let body_w = w * 4 / 5;
        let body_h = w / 2;
        let top_y = base_y - body_h;
        // The plate.
        ellipse(fb, cx, base_y, w / 2 + 8, 9, rgb(0xb8c8dc));
        ellipse(fb, cx, base_y - 2, w / 2 + 2, 7, rgb(0xe8f0f8));
        match cake.parts[0] {
            1 => {
                // Square: straight sides, a flat frosting top with drips.
                fb.fill(Rect::new(cx - body_w / 2, top_y + 8, body_w, body_h - 10), batter);
                fb.fill(Rect::new(cx - body_w / 2 - 2, top_y, body_w + 4, 16), frosting);
                for i in 0..6 {
                    let dx = cx - body_w / 2 + 8 + i * (body_w - 12) / 5;
                    disc(fb, dx, top_y + 16 + if i % 2 == 0 { 3 } else { 0 }, 5, frosting);
                }
            }
            2 => {
                // Heart: the batter is the heart, the frosting a smaller one.
                heart(fb, cx, top_y + body_h / 2, body_w, body_h + 14, batter);
                heart(fb, cx, top_y + body_h / 4, body_w * 3 / 4, body_h / 2 + 10, frosting);
            }
            _ => {
                // Round: a domed top under a frosting cap with drips.
                fb.fill(Rect::new(cx - body_w / 2, top_y + 14, body_w, body_h - 16), batter);
                ellipse(fb, cx, top_y + 14, body_w / 2, 15, batter);
                ellipse_rows(fb, cx, top_y + 14, body_w / 2 + 2, 17, top_y - 3, top_y + 16, frosting);
                for i in 0..6 {
                    let dx = cx - body_w / 2 + 8 + i * (body_w - 12) / 5;
                    disc(fb, dx, top_y + 17 + if i % 2 == 0 { 3 } else { 0 }, 5, frosting);
                }
            }
        }
        // The filling stripe across the middle, when there is one.
        if cake.parts[3] != 0 {
            let filling = FILLING_COLORS[cake.parts[3] as usize % FILLING_COLORS.len()];
            let stripe_w = if cake.parts[0] == 2 { body_w * 3 / 5 } else { body_w - 4 };
            fb.fill(Rect::new(cx - stripe_w / 2, base_y - body_h / 2 - 4, stripe_w, 9), filling);
        }
        // The topping.
        match cake.parts[4] {
            1 => {
                for dx in [-body_w / 4, 0, body_w / 4] {
                    line(fb, (cx + dx, top_y - 4), (cx + dx + 5, top_y - 14), 1, rgb(0x3f8a3c));
                    disc(fb, cx + dx, top_y - 2, 8, rgb(0xc22e4a));
                    disc(fb, cx + dx - 3, top_y - 5, 2, rgb(0xffd3e4));
                }
            }
            2 => {
                // Sprinkles, scattered the same way every time the cake is drawn.
                let colors = [rgb(0xe05252), rgb(0x5aa7e8), rgb(0xf2b705), rgb(0x6fc46a), rgb(0x8f6fd8)];
                let mut rng = Rng::new(0x5eed);
                for i in 0..16 {
                    let dx = rng.below(body_w.max(1) as usize) as i32 - body_w / 2;
                    let dy = rng.below(14) as i32;
                    let color = colors[i % colors.len()];
                    line(fb, (cx + dx, top_y + dy), (cx + dx + 5, top_y + dy + 2), 1, color);
                }
            }
            3 => {
                star(fb, cx, top_y - 12, 17, rgb(0xc97e35));
                star(fb, cx, top_y - 12, 14, GOLD);
            }
            _ => {}
        }
    }

    /// A Pairs card face: motifs 0..9 are little Purble looks, 9..18 little
    /// cakes, 18..32 more looks and cakes in other combinations (the
    /// Advanced 8x8 board needs 32), each distinct so pairs can be told
    /// apart. The free centre wears a gold star.
    fn draw_motif(fb: &mut Framebuffer, rect: Rect, motif: u8) {
        let cx = rect.x + rect.w / 2;
        if motif == PAIRS_FREE {
            star(fb, cx, rect.y + rect.h / 2, (rect.w.min(rect.h) / 3).max(6), GOLD);
        } else if motif < 9 || (18..26).contains(&motif) {
            let motif = if motif >= 18 { motif - 18 } else { motif };
            let look = Look::new(motif % 6, (motif / 3) % 3, motif % 3, (motif + 1) % 3, motif / 6);
            let r = (rect.w.min(rect.h) / 3).max(6);
            draw_purble(fb, cx, rect.y + rect.h / 2, r, look);
        } else {
            let m = if motif >= 26 { motif - 17 } else { motif - 9 };
            let cake = super::Cake { parts: [m / 3 % 3, m % 4, m % 6 % 4, 0, if m % 3 == 0 { 1 } else { 0 }] };
            draw_cake(fb, cx, rect.bottom() - rect.h / 5, rect.w * 4 / 5, cake);
        }
    }

    /// The back of a Pairs card: deep purple with a gold star, the same for all.
    fn draw_card_back(fb: &mut Framebuffer, rect: Rect) {
        fb.fill(rect, rgb(0x6a4fa3));
        fb.frame(rect, rgb(0x4a3060), rgb(0x4a3060));
        fb.frame(rect.inset(3, 3, 3, 3), rgb(0xcdbcf2), rgb(0xcdbcf2));
        star(fb, rect.x + rect.w / 2, rect.y + rect.h / 2, (rect.w.min(rect.h) / 4).max(4), GOLD);
        for (dx, dy) in [(8, 8), (rect.w - 9, 8), (8, rect.h - 9), (rect.w - 9, rect.h - 9)] {
            disc(fb, rect.x + dx, rect.y + dy, 2, rgb(0xcdbcf2));
        }
    }

    /// The program's own picture, drawn here (a purple Purble with a bow on the
    /// cream wall): 32×32, shrunk for 16. At most 16 colours, as the icon
    /// resource wants.
    pub fn program_icon(size: i32) -> Icon {
        let mut fb = Framebuffer::new(32, 32, 0);
        fb.fill(Rect::new(1, 1, 30, 30), WALL);
        fb.frame(Rect::new(1, 1, 30, 30), rgb(0x4a3060), rgb(0x4a3060));
        draw_purble(&mut fb, 16, 17, 11, Look::new(0, 0, 0, 0, 2));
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
    }

    /// Which screen is showing: the home screen's three choices, or one game.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Screen {
        Home,
        Game(MiniGame),
    }

    /// Something a click on the board can do. The painters and the press handler
    /// share the rectangles these come from, so what is drawn is what is clicked.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Action {
        Choose(MiniGame),
        Home,
        /// The screen's main button: deliver/next order, guess/play again, or
        /// a fresh Pairs board, depending on the game and where it stands.
        Primary,
        CakeChip(u8, u8),
        ShopChip(u8, u8),
        Card(u8),
        SneakPeek,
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
                (Key::Other(0x72), false, false) => Some(MenuAction::Run(Command::MainMenu)),
                (Key::Other(0x73), false, false) => Some(MenuAction::Run(Command::Statistics)),
                (Key::Other(0x74), false, false) => Some(MenuAction::Run(Command::Options)),
                (Key::Other(vk), false, false) if vk == u16::from(b'H') => {
                    Some(MenuAction::Run(Command::Hint))
                }
                _ => None,
            }
        }
    }

    // -- Layout -------------------------------------------------------------
    // One set of rectangles for painting and for clicking.

    /// A game's choice card on the home screen.
    fn home_panel(index: usize) -> Rect {
        Rect::new(BOARD.x + 20 + index as i32 * 208, BOARD.y + 118, 192, 252)
    }

    /// The left-hand panel of Comfy Cakes and Purble Shop (the order, the screen).
    fn left_panel() -> Rect {
        Rect::new(BOARD.x + 12, BOARD.y + 42, 248, 352)
    }

    /// The right-hand panel (your cake, your guess).
    fn right_panel() -> Rect {
        Rect::new(BOARD.x + 272, BOARD.y + 42, 356, 352)
    }

    fn home_button() -> Rect {
        Rect::new(BOARD.x + 12, BOARD.bottom() - 36, 120, 26)
    }

    fn peek_button() -> Rect {
        Rect::new(BOARD.x + 508, BOARD.y + 352, 108, 26)
    }

    fn primary_button() -> Rect {
        Rect::new(BOARD.right() - 172, BOARD.bottom() - 36, 160, 26)
    }

    /// One option chip in the right panel: `row` counts the attributes in play
    /// from the top, `option` the choices from the left.
    fn chip_rect(row: usize, option: usize) -> Rect {
        let panel = right_panel();
        Rect::new(panel.x + 76 + option as i32 * 56, panel.y + 152 + row as i32 * 38, 50, 30)
    }

    /// The attributes in play, in order: row `i` of the chips is attribute
    /// `active_attrs(...)[i]`.
    fn cake_rows(level: Level) -> Vec<usize> {
        (0..CAKE_ATTRS).filter(|&attr| cake_attr_active(level, attr)).collect()
    }

    fn shop_rows(level: Level) -> Vec<usize> {
        (0..SHOP_ATTRS).filter(|&attr| shop_attr_active(level, attr)).collect()
    }

    /// One Pairs card, the grid centred in its area.
    fn card_rect(game: &PurblePairs, index: usize) -> Rect {
        let area = Rect::new(BOARD.x + 12, BOARD.y + 42, 472, 352);
        let (cols, rows) = (game.cols() as i32, game.rows() as i32);
        let card_w = ((area.w - (cols + 1) * 8) / cols).min(96);
        let card_h = ((area.h - (rows + 1) * 8) / rows).min(110);
        let grid_w = cols * card_w + (cols - 1) * 8;
        let grid_h = rows * card_h + (rows - 1) * 8;
        let x0 = area.x + (area.w - grid_w) / 2;
        let y0 = area.y + (area.h - grid_h) / 2;
        let (col, row) = (index as i32 % cols, index as i32 / cols);
        Rect::new(x0 + col * (card_w + 8), y0 + row * (card_h + 8), card_w, card_h)
    }

    pub struct PurbleWindow {
        pub era: Era,
        pub level: Level,
        pub stats: Statistics,
        pub sound: bool,
        screen: Screen,
        cakes: Option<ComfyCakes>,
        shop: Option<PurbleShop>,
        pairs: Option<PurblePairs>,
        /// The look being assembled in Purble Shop.
        shop_guess: Look,
        /// Deals the next game's seed, so New Game never repeats itself.
        rng: Rng,
        /// Whether the game on screen already went into the statistics.
        recorded: bool,
        menus: MenuBar,
        active: bool,
        pressed: Option<Part>,
        overlay: Option<Overlay>,
        events: Vec<Event>,
        icon: Icon,
    }

    impl PurbleWindow {
        pub fn new(era: Era, seed: u64, sound: bool) -> Self {
            Self {
                era,
                level: Level::default(),
                stats: Statistics::default(),
                sound,
                screen: Screen::Home,
                cakes: None,
                shop: None,
                pairs: None,
                shop_guess: Look::default(),
                rng: Rng::new(seed),
                recorded: false,
                menus: MenuBar::default(),
                active: true,
                pressed: None,
                overlay: None,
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
            const OURS: [&str; 16] = [
                "cakes_played",
                "cakes_best_easy",
                "cakes_best_medium",
                "cakes_best_hard",
                "shop_played",
                "shop_won",
                "shop_best_easy",
                "shop_best_medium",
                "shop_best_hard",
                "pairs_played",
                "pairs_won",
                "pairs_best_easy",
                "pairs_best_medium",
                "pairs_best_hard",
                "level",
                "sound",
            ];
            let mut out = String::new();
            for line in existing.lines() {
                let key = line.split('=').next().map(str::trim).unwrap_or("");
                if !line.starts_with('#') && !OURS.contains(&key) && !line.trim().is_empty() {
                    out.push_str(line);
                    out.push_str("\r\n");
                }
            }
            out.push_str(&self.stats.to_text());
            out.push_str(&format!("level = {}\r\n", self.level.word()));
            out.push_str(if self.sound { "sound = on\r\n" } else { "sound = off\r\n" });
            out
        }

        /// Reads the settings file: statistics and options, defaults for the rest.
        /// The remembered level applies to the next game started, not to one
        /// already on screen.
        pub fn apply_settings(&mut self, text: &str) {
            self.stats = Statistics::parse(text);
            for line in text.lines() {
                let Some((key, value)) = line.split_once('=') else { continue };
                match (key.trim(), value.trim()) {
                    ("sound", "off") => self.sound = false,
                    ("sound", "on") => self.sound = true,
                    ("level", word) => {
                        if let Some(level) = Level::from_word(word) {
                            self.level = level;
                        }
                    }
                    _ => {}
                }
            }
        }

        /// Starts one of the three games fresh at the current level. A game left
        /// unfinished is simply left: nothing is recorded against the player.
        pub fn start_game(&mut self, game: MiniGame) {
            let seed = self.rng.next_u64();
            self.screen = Screen::Game(game);
            self.recorded = false;
            self.overlay = None;
            match game {
                MiniGame::Cakes => self.cakes = Some(ComfyCakes::new(self.level, seed)),
                MiniGame::Shop => {
                    self.shop = Some(PurbleShop::new(self.level, seed));
                    self.shop_guess = Look::default();
                }
                MiniGame::Pairs => self.pairs = Some(PurblePairs::new(self.level, seed)),
            }
        }

        /// Back to the home screen, where the three games are chosen.
        pub fn main_menu(&mut self) {
            self.screen = Screen::Home;
            self.overlay = None;
        }

        /// Hint H: in Pairs it is the Sneak Peek; elsewhere the help.
        pub fn hint(&mut self) {
            match self.screen {
                Screen::Game(MiniGame::Pairs) => {
                    if self.pairs.as_mut().is_some_and(PurblePairs::sneak_peek) {
                        self.cue(Cue::Flip);
                    }
                }
                _ => self.overlay = Some(Overlay::Help),
            }
        }

        /// New Game from the host, with a fresh seed: the game on screen starts
        /// over, or the home screen simply stays.
        pub fn new_game(&mut self, seed: u64) {
            self.rng = Rng::new(seed);
            if let Screen::Game(game) = self.screen {
                self.start_game(game);
            }
        }

        /// One second of whichever clock is running; true when the picture changed.
        pub fn tick_second(&mut self) -> bool {
            match self.screen {
                Screen::Game(MiniGame::Cakes) => {
                    let (changed, timed_out) = match &mut self.cakes {
                        Some(game) => {
                            let before = game.phase();
                            let changed = game.tick_second();
                            (changed, changed && before == CakesPhase::Building && game.phase() == CakesPhase::Feedback)
                        }
                        None => (false, false),
                    };
                    if timed_out {
                        self.cue(Cue::Bad);
                    }
                    changed
                }
                Screen::Game(MiniGame::Pairs) => self.pairs.as_mut().is_some_and(PurblePairs::tick_second),
                _ => false,
            }
        }

        pub fn clock_running(&self) -> bool {
            match self.screen {
                Screen::Game(MiniGame::Cakes) => {
                    self.cakes.as_ref().is_some_and(|game| game.phase() == CakesPhase::Building)
                }
                Screen::Game(MiniGame::Pairs) => {
                    self.pairs.as_ref().is_some_and(|game| (game.started() && !game.won()) || game.peeking())
                }
                _ => false,
            }
        }

        pub fn menu(&self, index: usize) -> Menu {
            let entries = entries(index)
                .iter()
                .map(|entry| match entry {
                    Some(cmd) => MenuEntry {
                        disabled: *cmd == Command::MainMenu && self.screen == Screen::Home,
                        mark: match cmd {
                            Command::Sound if self.sound => Some(Mark::Check),
                            _ if cmd.level() == Some(self.level) => Some(Mark::Bullet),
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
                Command::MainMenu => self.main_menu(),
                Command::Sound => {
                    self.sound = !self.sound;
                    self.events.push(Event::SettingsChanged);
                }
                Command::Hint => self.hint(),
                Command::Statistics => self.overlay = Some(Overlay::Statistics),
                Command::Options => self.overlay = Some(Overlay::Options),
                Command::HelpTopics => self.overlay = Some(Overlay::Help),
                Command::About => self.overlay = Some(Overlay::About),
                Command::NewGame | Command::Exit => return false,
                level_command => {
                    if let Some(level) = level_command.level() {
                        self.level = level;
                        self.events.push(Event::SettingsChanged);
                        if let Screen::Game(game) = self.screen {
                            self.start_game(game);
                        }
                    }
                }
            }
            true
        }

        /// Records a finished game in the statistics, once.
        fn record_finished(&mut self) {
            if self.recorded {
                return;
            }
            match self.screen {
                Screen::Game(MiniGame::Cakes) => {
                    let Some(game) = &self.cakes else { return };
                    if game.phase() != CakesPhase::RoundOver {
                        return;
                    }
                    self.stats.record_cakes(game.level(), game.score().max(0) as u32);
                }
                Screen::Game(MiniGame::Shop) => {
                    let Some(game) = &self.shop else { return };
                    if game.phase() == ShopPhase::Playing {
                        return;
                    }
                    self.stats.record_shop(game.level(), game.phase() == ShopPhase::Won, game.score());
                }
                Screen::Game(MiniGame::Pairs) => {
                    let Some(game) = &self.pairs else { return };
                    if !game.won() {
                        return;
                    }
                    self.stats.record_pairs(game.level(), true, game.score());
                }
                Screen::Home => return,
            }
            self.recorded = true;
            self.events.push(Event::SettingsChanged);
        }

        /// Carries out a click on the board.
        fn act(&mut self, action: Action) {
            match action {
                Action::Choose(game) => {
                    self.cue(Cue::Click);
                    self.start_game(game);
                }
                Action::Home => {
                    self.cue(Cue::Click);
                    self.main_menu();
                }
                Action::CakeChip(attr, option) => {
                    let chosen =
                        self.cakes.as_mut().is_some_and(|game| game.set_build(attr as usize, option as usize));
                    if chosen {
                        self.cue(Cue::Click);
                    }
                }
                Action::ShopChip(attr, option) => {
                    if self.shop.as_ref().is_some_and(|game| game.phase() == ShopPhase::Playing) {
                        self.shop_guess.parts[attr as usize] = option;
                        self.cue(Cue::Click);
                    }
                }
                Action::Card(index) => {
                    let outcome = self.pairs.as_mut().map(|game| {
                        let outcome = game.flip(index as usize);
                        (outcome, game.won())
                    });
                    match outcome {
                        Some((FlipOutcome::First, _)) => self.cue(Cue::Flip),
                        Some((FlipOutcome::Miss, _)) => self.cue(Cue::Bad),
                        Some((FlipOutcome::Match, true)) => {
                            self.cue(Cue::Win);
                            self.record_finished();
                        }
                        Some((FlipOutcome::Match, false)) => self.cue(Cue::Good),
                        _ => {}
                    }
                }
                Action::SneakPeek => self.hint(),
                Action::Primary => self.primary(),
            }
        }

        /// The main button of whichever game is showing.
        fn primary(&mut self) {
            match self.screen {
                Screen::Home => {}
                Screen::Game(MiniGame::Cakes) => {
                    match self.cakes.as_ref().map(ComfyCakes::phase) {
                        Some(CakesPhase::Building) => {
                            if let Some(delivery) = self.cakes.as_mut().and_then(ComfyCakes::deliver) {
                                self.cue(if delivery.perfect { Cue::Good } else { Cue::Bad });
                            }
                        }
                        Some(CakesPhase::Feedback) => {
                            if let Some(game) = &mut self.cakes {
                                game.next_order();
                            }
                            if self.cakes.as_ref().is_some_and(|game| game.phase() == CakesPhase::RoundOver) {
                                self.cue(Cue::Win);
                                self.record_finished();
                            } else {
                                self.cue(Cue::Click);
                            }
                        }
                        Some(CakesPhase::RoundOver) => {
                            self.cue(Cue::Click);
                            self.start_game(MiniGame::Cakes);
                        }
                        None => {}
                    }
                }
                Screen::Game(MiniGame::Shop) => {
                    if self.shop.as_ref().is_some_and(|game| game.phase() == ShopPhase::Playing) {
                        let guess = self.shop_guess;
                        if let Some(outcome) = self.shop.as_mut().and_then(|game| game.guess(guess)) {
                            if outcome.won {
                                self.cue(Cue::Win);
                                self.record_finished();
                            } else if outcome.lost {
                                self.cue(Cue::Bad);
                                self.record_finished();
                            } else {
                                self.cue(Cue::Click);
                            }
                        }
                    } else if self.shop.is_some() {
                        self.cue(Cue::Click);
                        self.start_game(MiniGame::Shop);
                    }
                }
                Screen::Game(MiniGame::Pairs) => {
                    self.cue(Cue::Click);
                    self.start_game(MiniGame::Pairs);
                }
            }
        }

        /// Everything clickable on the board right now, with its rectangle.
        fn hotspots(&self) -> Vec<(Rect, Action)> {
            let mut spots = Vec::new();
            match self.screen {
                Screen::Home => {
                    for (index, game) in MiniGame::ALL.into_iter().enumerate() {
                        spots.push((home_panel(index), Action::Choose(game)));
                    }
                }
                Screen::Game(game) => {
                    spots.push((home_button(), Action::Home));
                    spots.push((primary_button(), Action::Primary));
                    match game {
                        MiniGame::Cakes => {
                            if let Some(cakes) = &self.cakes
                                && cakes.phase() == CakesPhase::Building
                            {
                                for (row, attr) in cake_rows(cakes.level()).into_iter().enumerate() {
                                    for option in 0..CAKE_OPTIONS[attr].len() {
                                        spots.push((
                                            chip_rect(row, option),
                                            Action::CakeChip(attr as u8, option as u8),
                                        ));
                                    }
                                }
                            }
                        }
                        MiniGame::Shop => {
                            if let Some(shop) = &self.shop
                                && shop.phase() == ShopPhase::Playing
                            {
                                for (row, attr) in shop_rows(shop.level()).into_iter().enumerate() {
                                    for option in 0..shop_option_count(shop.level(), attr) {
                                        spots.push((
                                            chip_rect(row, option),
                                            Action::ShopChip(attr as u8, option as u8),
                                        ));
                                    }
                                }
                            }
                        }
                        MiniGame::Pairs => {
                            if let Some(pairs) = &self.pairs {
                                for index in 0..pairs.cards().len() {
                                    spots.push((card_rect(pairs, index), Action::Card(index as u8)));
                                }
                                if pairs.peeks_used() == 0 && !pairs.won() {
                                    spots.push((peek_button(), Action::SneakPeek));
                                }
                            }
                        }
                    }
                }
            }
            spots
        }

        fn primary_label(&self) -> &'static str {
            match self.screen {
                Screen::Game(MiniGame::Cakes) => match self.cakes.as_ref().map(ComfyCakes::phase) {
                    Some(CakesPhase::Building) => "Deliver Cake",
                    Some(CakesPhase::Feedback) => "Next Order",
                    _ => "Play Again",
                },
                Screen::Game(MiniGame::Shop) => match self.shop.as_ref().map(PurbleShop::phase) {
                    Some(ShopPhase::Playing) => "Guess!",
                    _ => "Play Again",
                },
                Screen::Game(MiniGame::Pairs) => "New Board",
                Screen::Home => "",
            }
        }

        fn status_message(&self) -> String {
            match self.screen {
                Screen::Home => "Pick a game to play!".to_string(),
                Screen::Game(MiniGame::Cakes) => match &self.cakes {
                    Some(game) => match game.phase() {
                        CakesPhase::Building => {
                            format!(
                                "Order {} of {}: build the cake the customer asked for.",
                                game.served() + 1,
                                game.total_orders()
                            )
                        }
                        CakesPhase::Feedback => match game.last_delivery() {
                            Some(delivery) if delivery.timed_out => {
                                "Time ran out! The customer left without a cake.".to_string()
                            }
                            Some(delivery) if delivery.perfect => {
                                format!("Perfect cake! {} points.", delivery.points)
                            }
                            Some(delivery) => {
                                let wrong: Vec<&str> = (0..CAKE_ATTRS)
                                    .filter(|&attr| cake_attr_active(game.level(), attr) && !delivery.correct[attr])
                                    .map(|attr| CAKE_ATTR_NAMES[attr])
                                    .collect();
                                format!("Not quite: the {} differed. {} points.", wrong.join(" and "), delivery.points)
                            }
                            None => String::new(),
                        },
                        CakesPhase::RoundOver => {
                            format!("Round over! {} perfect cakes, {} points.", game.perfects(), game.score())
                        }
                    },
                    None => String::new(),
                },
                Screen::Game(MiniGame::Shop) => match &self.shop {
                    Some(game) => match game.phase() {
                        ShopPhase::Playing => match game.history().last() {
                            Some((_, correct)) => format!(
                                "{correct} of {} features right. {} guesses left.",
                                super::shop_active_count(game.level()),
                                if game.guesses_allowed() == usize::MAX { "no limit".to_string() } else { game.guesses_left().to_string() }
                            ),
                            None => "Who is hiding behind the screen? Make a guess!".to_string(),
                        },
                        ShopPhase::Won => format!("You found the Purble! {} points.", game.score()),
                        ShopPhase::Lost => "Out of guesses! Here is who was hiding.".to_string(),
                    },
                    None => String::new(),
                },
                Screen::Game(MiniGame::Pairs) => match &self.pairs {
                    Some(game) if game.won() => {
                        format!("You found every pair in {} tries! {} points.", game.tries(), game.score())
                    }
                    Some(game) => format!(
                        "Pairs found: {} of {}. Tries: {}.",
                        game.pairs_found(),
                        game.pairs_total(),
                        game.tries()
                    ),
                    None => String::new(),
                },
            }
        }

        fn overlay_lines(&self, overlay: Overlay) -> (String, Vec<String>) {
            match overlay {
                Overlay::Statistics => {
                    let best = |game: MiniGame| {
                        Level::ALL.iter().map(|level| self.stats.best(game, *level)).max().unwrap_or(0)
                    };
                    (
                        "Statistics".to_string(),
                        vec![
                            format!("Comfy Cakes: played {}, best {}, rank {}", self.stats.cakes_played, best(MiniGame::Cakes), rank_for(MiniGame::Cakes, best(MiniGame::Cakes))),
                            format!("Purble Shop: played {}, won {}, best {}, rank {}", self.stats.shop_played, self.stats.shop_won, best(MiniGame::Shop), rank_for(MiniGame::Shop, best(MiniGame::Shop))),
                            format!("Purble Pairs: played {}, won {}, best {}, rank {}", self.stats.pairs_played, self.stats.pairs_won, best(MiniGame::Pairs), rank_for(MiniGame::Pairs, best(MiniGame::Pairs))),
                        ],
                    )
                }
                Overlay::Options => (
                    "Options".to_string(),
                    vec![
                        format!("Level: {} (Game menu)", self.level.label()),
                        format!("Sound: {} (Game menu)", if self.sound { "on" } else { "off" }),
                        "Beginner, Intermediate and Advanced set how much".into(),
                        "each game asks of you.".into(),
                    ],
                ),
                Overlay::About => (
                    "About Purble Place".to_string(),
                    vec![
                        "Purble Place for Bevel Frutivia.".into(),
                        "Three little games recreated natively: Comfy Cakes,".into(),
                        "Purble Shop and Purble Pairs, with our own round".into(),
                        "creatures, cakes and sounds, all drawn by code.".into(),
                        "No Microsoft code or assets are used.".into(),
                    ],
                ),
                Overlay::Help => match self.screen {
                    Screen::Home => (
                        "How to play Purble Place".to_string(),
                        vec![
                            "Pick one of the three games:".into(),
                            "".into(),
                            "Comfy Cakes: build the cake each customer orders.".into(),
                            "Purble Shop: guess who is hiding behind the screen.".into(),
                            "Purble Pairs: turn the cards and find the pairs.".into(),
                            "".into(),
                            "The Game menu sets the level: Beginner, Intermediate".into(),
                            "or Advanced. F3 returns to this main menu.".into(),
                            "F2 starts the game over. Esc comes back here.".into(),
                        ],
                    ),
                    Screen::Game(MiniGame::Cakes) => (
                        "How to play Comfy Cakes".to_string(),
                        vec![
                            "The customer on the left ordered a cake. Build the".into(),
                            "same cake on the right by clicking each layer's".into(),
                            "choice, then press Deliver Cake before time runs out.".into(),
                            "".into(),
                            "A right cake earns points by level; a wrong one".into(),
                            "loses the same. Losing too many ends the round.".into(),
                            "for each layer that matched, and the order list".into(),
                            "shows which layers differed.".into(),
                            "".into(),
                            "Harder levels add layers and shorten the clock.".into(),
                        ],
                    ),
                    Screen::Game(MiniGame::Shop) => (
                        "How to play Purble Shop".to_string(),
                        vec![
                            "A Purble is hiding behind the screen. Build a guess".into(),
                            "on the right and press Guess!".into(),
                            "".into(),
                            "You are told how many features you got right, but".into(),
                            "not which ones. Change one feature at a time and".into(),
                            "watch the count to work out who is hiding.".into(),
                            "".into(),
                            "Find the Purble before your guesses run out.".into(),
                            "Harder levels add a hat to guess and fewer guesses.".into(),
                        ],
                    ),
                    Screen::Game(MiniGame::Pairs) => (
                        "How to play Purble Pairs".to_string(),
                        vec![
                            "Click a card to turn it over, then click another.".into(),
                            "If the two pictures match, the pair stays face up.".into(),
                            "If they differ, they stay showing until you turn".into(),
                            "the next card, so you can memorise them.".into(),
                            "".into(),
                            "Find every pair. Fewer tries and a faster time".into(),
                            "earn more points. Harder levels deal a bigger grid.".into(),
                        ],
                    ),
                },
            }
        }
    }

    impl PurbleWindow {
        /// The game's name at the left of the board, its score line at the right.
        fn paint_header(&self, fb: &mut Framebuffer, fonts: &Fonts, title: &str, right: &str) {
            fonts.bold.draw(fb, BOARD.x + 12, BOARD.y + 12, title, INK);
            let x = BOARD.right() - 12 - fonts.regular.measure(right);
            fonts.regular.draw(fb, x, BOARD.y + 12, right, INK_SOFT);
        }

        /// A raised button in the era's own colours, with a centred label.
        fn paint_button(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, rect: Rect, label: &str) {
            let c = &theme.colors;
            fb.fill(rect, c.face);
            fb.frame(rect, c.highlight, c.dark_shadow);
            fb.frame(rect.inset(1, 1, 1, 1), c.light, c.shadow);
            centered(fonts.bold, fb, rect.x + rect.w / 2, rect.y + rect.h / 2 - 6, label, c.text);
        }

        /// One option chip. The chosen one wears a thick plum frame; chips that
        /// cannot be clicked right now (feedback showing, game over) are dimmed.
        fn paint_chip(
            &self,
            fb: &mut Framebuffer,
            fonts: &Fonts,
            rect: Rect,
            label: &str,
            bg: u32,
            text: u32,
            chosen: bool,
            enabled: bool,
        ) {
            fb.fill(rect, if enabled { bg } else { PANEL });
            let edge = if chosen { INK } else { rgb(0xcbb8dd) };
            fb.frame(rect, edge, edge);
            if chosen {
                fb.frame(rect.inset(1, 1, 1, 1), edge, edge);
                star(fb, rect.right() - 7, rect.y + 7, 5, GOLD);
            }
            let color = if enabled { text } else { INK_SOFT };
            centered(fonts.regular, fb, rect.x + rect.w / 2, rect.y + rect.h / 2 - 6, label, color);
        }

        fn paint_home(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
            centered(fonts.bold, fb, BOARD.x + BOARD.w / 2, BOARD.y + 26, "Purble Place", INK);
            centered(fonts.regular, fb, BOARD.x + BOARD.w / 2, BOARD.y + 48, "Three little games to play!", INK_SOFT);
            // A row of friends under the title.
            let friends = [Look::new(0, 1, 0, 0, 2), Look::new(1, 0, 0, 1, 0), Look::new(2, 0, 2, 0, 1)];
            for (i, look) in friends.into_iter().enumerate() {
                draw_purble(fb, BOARD.x + BOARD.w / 2 - 56 + i as i32 * 56, BOARD.y + 86, 20, look);
            }
            let bands = [rgb(0xe86a9c), rgb(0x8f6fd8), rgb(0x3fbfae)];
            let descriptions: [[&str; 2]; 3] = [
                ["Build the cake each", "customer orders!"],
                ["Who is hiding", "behind the screen?"],
                ["Turn the cards and", "find the pairs!"],
            ];
            for (index, game) in MiniGame::ALL.into_iter().enumerate() {
                let rect = home_panel(index);
                panel(fb, rect, bands[index]);
                fb.fill(Rect::new(rect.x + 2, rect.y + 2, rect.w - 4, 32), bands[index]);
                centered(fonts.bold, fb, rect.x + rect.w / 2, rect.y + 12, game.title(), rgb(0xffffff));
                // Each game's little scene.
                match game {
                    MiniGame::Cakes => {
                        draw_purble(fb, rect.x + 48, rect.y + 96, 30, Look::new(1, 0, 0, 1, 2));
                        draw_cake(
                            fb,
                            rect.x + 132,
                            rect.y + 132,
                            92,
                            super::Cake { parts: [0, 2, 1, 1, 1] },
                        );
                    }
                    MiniGame::Shop => {
                        let curtain = Rect::new(rect.x + 22, rect.y + 46, 104, 92);
                        for stripe in 0..8 {
                            let color = if stripe % 2 == 0 { rgb(0x8f6fd8) } else { rgb(0x7a5ac4) };
                            fb.fill(Rect::new(curtain.x + stripe * 13, curtain.y, 13, curtain.h), color);
                        }
                        fb.frame(curtain, rgb(0x5e439e), rgb(0x5e439e));
                        centered(fonts.bold, fb, curtain.x + curtain.w / 2, curtain.y + 40, "?", rgb(0xffffff));
                        draw_purble(fb, rect.x + 152, rect.y + 96, 30, Look::new(3, 1, 1, 0, 3));
                    }
                    MiniGame::Pairs => {
                        let back = Rect::new(rect.x + 30, rect.y + 48, 58, 84);
                        let face = Rect::new(rect.x + 104, rect.y + 48, 58, 84);
                        draw_card_back(fb, back);
                        fb.fill(face, rgb(0xffffff));
                        fb.frame(face, INK, INK);
                        draw_motif(fb, face, 0);
                    }
                }
                for (line, text) in descriptions[index].into_iter().enumerate() {
                    centered(fonts.regular, fb, rect.x + rect.w / 2, rect.y + 152 + line as i32 * 16, text, INK);
                }
                let best = self.stats.best(game, self.level);
                if best > 0 {
                    let text = format!("Best on {}: {best}", self.level.label());
                    centered(fonts.regular, fb, rect.x + rect.w / 2, rect.y + 190, &text, INK_SOFT);
                }
                let play = Rect::new(rect.x + rect.w / 2 - 55, rect.bottom() - 40, 110, 26);
                self.paint_button(fb, theme, fonts, play, "Play");
            }
            let hint = format!("Level: {} (change it in the Game menu)", self.level.label());
            centered(fonts.regular, fb, BOARD.x + BOARD.w / 2, BOARD.bottom() - 24, &hint, INK_SOFT);
        }

        fn paint_cakes(&self, fb: &mut Framebuffer, _theme: &Theme, fonts: &Fonts) {
            let Some(game) = &self.cakes else { return };
            let right = format!(
                "{}   Score: {}   Best: {}",
                game.level().label(),
                game.score(),
                self.stats.best(MiniGame::Cakes, game.level())
            );
            self.paint_header(fb, fonts, "Comfy Cakes", &right);
            // The order, on the left.
            let left = left_panel();
            panel(fb, left, rgb(0xe86a9c));
            fonts.bold.draw(fb, left.x + 14, left.y + 10, "The order", INK);
            // The clock: a bar that empties, red in its last ten seconds.
            let bar = Rect::new(left.x + 128, left.y + 10, 104, 10);
            fb.fill(bar, rgb(0xe8dcc0));
            fb.frame(bar, INK_SOFT, INK_SOFT);
            let full = bar.w * game.seconds_left() as i32 / game.seconds_per_order().max(1) as i32;
            let bar_color = if game.seconds_left() <= 10 { BAD } else { GOOD };
            if game.phase() == CakesPhase::Building && full > 2 {
                fb.fill(Rect::new(bar.x + 1, bar.y + 1, full - 2, bar.h - 2), bar_color);
            }
            let customer = Look::new((game.served() % 4) as u8, 0, 0, 1, (game.served() % 4) as u8);
            draw_purble(fb, left.x + 46, left.y + 66, 30, customer);
            fonts.regular.draw(fb, left.x + 88, left.y + 48, "One cake,", INK);
            fonts.regular.draw(fb, left.x + 88, left.y + 64, "please!", INK);
            draw_cake(fb, left.x + left.w / 2, left.y + 196, 140, game.order());
            // What was ordered, with a tick or a cross once it is delivered.
            let delivery = game.last_delivery();
            for (row, attr) in cake_rows(game.level()).into_iter().enumerate() {
                let y = left.y + 222 + row as i32 * 24;
                let wanted = game.order().part_name(attr);
                let text = match delivery {
                    Some(d) if !d.correct[attr] => {
                        format!("{}: {wanted} (not {})", CAKE_ATTR_NAMES[attr], game.build().part_name(attr))
                    }
                    _ => format!("{}: {wanted}", CAKE_ATTR_NAMES[attr]),
                };
                fonts.regular.draw(fb, left.x + 20, y, &text, INK);
                if let Some(d) = delivery {
                    let (mx, my) = (left.right() - 26, y + 5);
                    if d.correct[attr] {
                        line(fb, (mx - 6, my), (mx - 1, my + 5), 1, GOOD);
                        line(fb, (mx - 1, my + 5), (mx + 7, my - 6), 1, GOOD);
                    } else {
                        line(fb, (mx - 5, my - 5), (mx + 5, my + 5), 1, BAD);
                        line(fb, (mx + 5, my - 5), (mx - 5, my + 5), 1, BAD);
                    }
                }
            }
            // Your cake, on the right, with a row of choices per layer.
            let right_panel = right_panel();
            panel(fb, right_panel, rgb(0xe86a9c));
            fonts.bold.draw(fb, right_panel.x + 14, right_panel.y + 10, "Your cake", INK);
            draw_cake(fb, right_panel.x + right_panel.w / 2, right_panel.y + 140, 150, game.build());
            let enabled = game.phase() == CakesPhase::Building;
            for (row, attr) in cake_rows(game.level()).into_iter().enumerate() {
                let chip = chip_rect(row, 0);
                fonts.regular.draw(fb, right_panel.x + 12, chip.y + 9, CAKE_ATTR_NAMES[attr], INK);
                for (option, name) in CAKE_OPTIONS[attr].iter().enumerate() {
                    let (bg, text) = cake_chip_colors(attr, option);
                    let chosen = game.build().parts[attr] as usize == option;
                    self.paint_chip(fb, fonts, chip_rect(row, option), name, bg, text, chosen, enabled);
                }
            }
        }

        fn paint_shop(&self, fb: &mut Framebuffer, _theme: &Theme, fonts: &Fonts) {
            let Some(game) = &self.shop else { return };
            let right = format!(
                "{}   Guesses left: {}   Best: {}",
                game.level().label(),
                if game.guesses_allowed() == usize::MAX { "no limit".to_string() } else { game.guesses_left().to_string() },
                self.stats.best(MiniGame::Shop, game.level())
            );
            self.paint_header(fb, fonts, "Purble Shop", &right);
            // The screen, on the left.
            let left = left_panel();
            panel(fb, left, rgb(0x8f6fd8));
            fonts.bold.draw(fb, left.x + 14, left.y + 10, "Who is hiding?", INK);
            let curtain = Rect::new(left.x + 24, left.y + 34, 200, 132);
            match game.revealed() {
                Some(secret) => {
                    fb.fill(curtain, rgb(0xf3eaff));
                    fb.frame(curtain, rgb(0x5e439e), rgb(0x5e439e));
                    draw_purble(fb, curtain.x + curtain.w / 2, curtain.y + curtain.h / 2 + 6, 48, secret);
                }
                None => {
                    for stripe in 0..10 {
                        let color = if stripe % 2 == 0 { rgb(0x8f6fd8) } else { rgb(0x7a5ac4) };
                        fb.fill(Rect::new(curtain.x + stripe * 20, curtain.y, 20, curtain.h), color);
                    }
                    fb.frame(curtain, rgb(0x5e439e), rgb(0x5e439e));
                    // A silhouette with two eyes peeking out.
                    let (cx, cy) = (curtain.x + curtain.w / 2, curtain.y + curtain.h / 2 + 8);
                    ellipse(fb, cx, cy, 46, 43, rgb(0x4a3060));
                    for side in [-1, 1] {
                        disc(fb, cx + side * 17, cy - 14, 9, rgb(0xffffff));
                        disc(fb, cx + side * 20, cy - 14, 4, rgb(0x2e1a3e));
                    }
                }
            }
            // The guesses so far, and how many features each got right.
            let active = super::shop_active_count(game.level());
            if game.history().is_empty() {
                fonts.regular.draw(fb, left.x + 20, left.y + 182, "No guesses yet.", INK_SOFT);
            }
            for (index, (look, correct)) in game.history().iter().enumerate() {
                let y = left.y + 182 + index as i32 * 16;
                draw_purble(fb, left.x + 30, y + 6, 8, *look);
                let text = format!("{}. {correct} of {active} right", index + 1);
                fonts.regular.draw(fb, left.x + 48, y, &text, INK);
            }
            // Your guess, on the right.
            let right_panel = right_panel();
            panel(fb, right_panel, rgb(0x8f6fd8));
            fonts.bold.draw(fb, right_panel.x + 14, right_panel.y + 10, "Your guess", INK);
            draw_purble(fb, right_panel.x + right_panel.w / 2, right_panel.y + 88, 50, self.shop_guess);
            let enabled = game.phase() == ShopPhase::Playing;
            for (row, attr) in shop_rows(game.level()).into_iter().enumerate() {
                let chip = chip_rect(row, 0);
                fonts.regular.draw(fb, right_panel.x + 12, chip.y + 9, SHOP_ATTR_NAMES[attr], INK);
                for (option, name) in SHOP_OPTIONS[attr].iter().take(shop_option_count(game.level(), attr)).enumerate() {
                    let (bg, text) = if attr == 0 {
                        (PURBLE_COLORS[option].0, rgb(0xffffff))
                    } else {
                        (rgb(0xffffff), INK)
                    };
                    let chosen = self.shop_guess.parts[attr] as usize == option;
                    self.paint_chip(fb, fonts, chip_rect(row, option), name, bg, text, chosen, enabled);
                }
            }
        }

        fn paint_pairs(&self, fb: &mut Framebuffer, _theme: &Theme, fonts: &Fonts) {
            let Some(game) = &self.pairs else { return };
            let right = format!("{}   Score: {}", game.level().label(), game.score());
            self.paint_header(fb, fonts, "Purble Pairs", &right);
            for index in 0..game.cards().len() {
                let rect = card_rect(game, index);
                if game.is_face_up(index) {
                    let bg = if game.is_matched(index) { rgb(0xe4f5e0) } else { rgb(0xffffff) };
                    fb.fill(rect, bg);
                    let edge = if game.is_matched(index) { GOOD } else { GOLD };
                    fb.frame(rect, edge, edge);
                    fb.frame(rect.inset(1, 1, 1, 1), edge, edge);
                    draw_motif(fb, rect, game.cards()[index]);
                } else {
                    draw_card_back(fb, rect);
                }
            }
            // The score card at the right.
            let card = Rect::new(BOARD.x + 496, BOARD.y + 42, 132, 352);
            panel(fb, card, rgb(0x3fbfae));
            let lines = [
                ("Pairs", format!("{} of {}", game.pairs_found(), game.pairs_total())),
                ("Tries", game.tries().to_string()),
                ("Time", format!("{}s", game.seconds())),
                ("Score", game.score().to_string()),
                ("Best", self.stats.best(MiniGame::Pairs, game.level()).to_string()),
            ];
            for (index, (label, value)) in lines.into_iter().enumerate() {
                let y = card.y + 18 + index as i32 * 44;
                fonts.regular.draw(fb, card.x + 14, y, label, INK_SOFT);
                fonts.bold.draw(fb, card.x + 14, y + 16, &value, INK);
            }
            if game.peeks_used() == 0 && !game.won() {
                let button = peek_button();
                panel(fb, button, GOLD);
                centered(fonts.bold, fb, button.x + button.w / 2, button.y + 6, "Sneak Peek", INK);
            }
            let rank = rank_for(MiniGame::Pairs, self.stats.best(MiniGame::Pairs, game.level()));
            centered(fonts.regular, fb, card.x + card.w / 2, card.bottom() - 34, rank, INK_SOFT);
            if game.won() {
                star(fb, card.x + card.w / 2, card.bottom() - 64, 20, GOLD);
                centered(fonts.bold, fb, card.x + card.w / 2, card.bottom() - 18, "You win!", GOOD);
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
    }

    /// A cake chip's colours: the layer's own colour where it has one, so the
    /// choices read at a glance; white where it does not.
    fn cake_chip_colors(attr: usize, option: usize) -> (u32, u32) {
        match attr {
            1 => (BATTER_COLORS[option], if option == 1 { rgb(0xffffff) } else { INK }),
            2 => (FROSTING_COLORS[option], INK),
            3 if option != 0 => (FILLING_COLORS[option], if option == 2 { INK } else { rgb(0xffffff) }),
            _ => (rgb(0xffffff), INK),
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

    impl Form for PurbleWindow {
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
            fb.fill(BOARD, WALL);
            match self.screen {
                Screen::Home => self.paint_home(fb, theme, fonts),
                Screen::Game(MiniGame::Cakes) => self.paint_cakes(fb, theme, fonts),
                Screen::Game(MiniGame::Shop) => self.paint_shop(fb, theme, fonts),
                Screen::Game(MiniGame::Pairs) => self.paint_pairs(fb, theme, fonts),
            }
            if self.screen != Screen::Home {
                self.paint_button(fb, theme, fonts, home_button(), "Main Menu");
                self.paint_button(fb, theme, fonts, primary_button(), self.primary_label());
            }
            // The status line: what just happened, or what to do next.
            let c = &theme.colors;
            let status = Rect::new(BOARD.x, BOARD.bottom(), BOARD.w, STATUS_H);
            fb.fill(status, c.face);
            fb.hline(status.x, status.y, status.w, c.shadow);
            fonts.regular.draw(fb, status.x + 4, status.y + 3, &self.status_message(), c.text);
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
                if self.overlay.take().is_none() && self.screen != Screen::Home {
                    self.main_menu();
                }
                return Some(Vec::new());
            }
            if key == Key::Enter
                && self.overlay.is_none()
                && self.screen != Screen::Home
                && self.menus.chosen.is_none()
            {
                self.primary();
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
            // 1, 2 and 3 pick a game on the home screen.
            if self.screen == Screen::Home && self.overlay.is_none() {
                let picked = ch.to_digit(10).and_then(|d| usize::try_from(d).ok()).filter(|d| (1..=3).contains(d));
                if let Some(index) = picked {
                    self.act(Action::Choose(MiniGame::ALL[index - 1]));
                    return Vec::new();
                }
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
                self.overlay = None;
                return Press::Done;
            }
            match part {
                Some(Part::Board) => {
                    if let Some((_, action)) = self.hotspots().into_iter().find(|(rect, _)| rect.contains(x, y)) {
                        self.act(action);
                    }
                    Press::Done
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
            Some(Vec::new())
        }

        fn button(&mut self, button: Button, down: bool, x: i32, y: i32) -> Vec<Effect<Part>> {
            if button != Button::Right || down {
                return Vec::new();
            }
            if kit::TITLE_ROWS.contains(&y) && matches!(self.hit(x, y), None | Some(Part::Icon)) {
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

        fn window() -> PurbleWindow {
            PurbleWindow::new(Era::Win98, 42, true)
        }

        fn fonts() -> (Font, Font) {
            (
                Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap(),
                Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap(),
            )
        }

        fn click(form: &mut PurbleWindow, rect: Rect) {
            let mut input = Controller::default();
            input.mouse_down(form, rect.x + rect.w / 2, rect.y + rect.h / 2);
            input.mouse_up(form, rect.x + rect.w / 2, rect.y + rect.h / 2);
        }

        #[test]
        fn the_home_screen_chooses_a_game_and_the_cake_can_be_delivered() {
            let mut form = window();
            click(&mut form, home_panel(0));
            assert_eq!(form.screen, Screen::Game(MiniGame::Cakes));
            let order = form.cakes.as_ref().unwrap().order();
            // Click the chips that match the order, layer by layer.
            for (row, attr) in cake_rows(Level::Easy).into_iter().enumerate() {
                click(&mut form, chip_rect(row, order.parts[attr] as usize));
            }
            assert_eq!(form.cakes.as_ref().unwrap().build(), order);
            click(&mut form, primary_button());
            let game = form.cakes.as_ref().unwrap();
            assert_eq!(game.phase(), CakesPhase::Feedback);
            assert!(game.last_delivery().unwrap().perfect);
            assert!(form.take_events().iter().any(|e| matches!(e, Event::Cue(Cue::Good))));
            // Next order, then back home.
            click(&mut form, primary_button());
            assert_eq!(form.cakes.as_ref().unwrap().phase(), CakesPhase::Building);
            click(&mut form, home_button());
            assert_eq!(form.screen, Screen::Home);
        }

        #[test]
        fn the_shop_guess_is_built_by_clicking_and_counted() {
            let mut form = window();
            form.start_game(MiniGame::Shop);
            // Beginner: three rows of chips. Pick the second colour and happy eyes.
            click(&mut form, chip_rect(0, 1));
            click(&mut form, chip_rect(1, 1));
            assert_eq!(form.shop_guess.parts[0], 1);
            assert_eq!(form.shop_guess.parts[1], 1);
            click(&mut form, primary_button());
            let game = form.shop.as_ref().unwrap();
            assert_eq!(game.history().len(), 1);
            assert_eq!(game.guesses_allowed(), usize::MAX);
            assert!(game.history()[0].1 <= 3);
            assert!(!form.status_message().is_empty());
        }

        #[test]
        fn pairs_cards_turn_by_clicking_and_a_win_is_recorded() {
            let mut form = window();
            form.start_game(MiniGame::Pairs);
            let cards = form.pairs.as_ref().unwrap().cards().to_vec();
            let partner = (1..cards.len()).find(|&i| cards[i] == cards[0]).unwrap();
            let first_rect = card_rect(form.pairs.as_ref().unwrap(), 0);
            let partner_rect = card_rect(form.pairs.as_ref().unwrap(), partner);
            click(&mut form, first_rect);
            assert!(form.pairs.as_ref().unwrap().is_face_up(0));
            click(&mut form, partner_rect);
            assert_eq!(form.pairs.as_ref().unwrap().pairs_found(), 1);
            // Clear the rest of the board by clicking each pair.
            for motif in 0..super::super::PAIRS_MOTIFS {
                let spots: Vec<usize> = (0..cards.len())
                    .filter(|&i| cards[i] == motif && !form.pairs.as_ref().unwrap().is_matched(i))
                    .collect();
                if spots.len() == 2 {
                    for spot in spots {
                        let rect = card_rect(form.pairs.as_ref().unwrap(), spot);
                        click(&mut form, rect);
                    }
                }
            }
            assert!(form.pairs.as_ref().unwrap().won());
            assert_eq!(form.stats.pairs_played, 1);
            assert_eq!(form.stats.pairs_won, 1);
            assert!(form.take_events().contains(&Event::SettingsChanged));
        }

        #[test]
        fn settings_round_trip_and_the_level_menu_restarts_the_game() {
            let mut form = window();
            form.stats.record_cakes(Level::Hard, 900);
            form.level = Level::Medium;
            form.sound = false;
            let text = form.settings_merged_into("# mine\r\nnote = keep me\r\nlevel = hard\r\n");
            assert!(text.contains("note = keep me\r\n"), "{text}");
            assert!(text.contains("level = medium\r\n"), "{text}");
            let mut other = window();
            other.apply_settings(&text);
            assert_eq!(other.stats, form.stats);
            assert_eq!(other.level, Level::Medium);
            assert!(!other.sound);
            // Choosing Hard in the menu starts the game on screen over, harder.
            other.start_game(MiniGame::Pairs);
            assert_eq!(other.pairs.as_ref().unwrap().cols(), 6, "Intermediate 6x6");
            assert!(other.command(Command::LevelHard));
            assert_eq!(other.level, Level::Hard);
            assert_eq!(other.pairs.as_ref().unwrap().cols(), 8, "Advanced 8x8");
            assert_eq!(other.menu(0).entries.len(), GAME_MENU.len());
            assert_eq!(command_at(0, 0), Some(Command::NewGame));
            assert_eq!(command_at(0, 1), Some(Command::MainMenu));
            assert_eq!(command_at(0, 2), Some(Command::Hint));
            assert_eq!(command_at(1, 2), Some(Command::About));
            assert!(!other.command(Command::NewGame));
            assert!(!other.command(Command::Exit));
        }

        #[test]
        fn every_screen_paints_and_the_icon_stays_within_sixteen_colours() {
            let (regular, bold) = fonts();
            let fonts = Fonts { regular: &regular, bold: &bold };
            let mut form = window();
            form.layout(&fonts);
            let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0);
            form.paint(&mut fb, theme::theme(Era::Win98), &fonts);
            assert_eq!(fb.get(BOARD.x + 2, BOARD.y + 2), WALL);
            for game in MiniGame::ALL {
                form.start_game(game);
                form.paint(&mut fb, theme::theme(Era::Win98), &fonts);
                assert_eq!(fb.get(BOARD.x + 2, BOARD.y + 2), WALL);
            }
            form.command(Command::HelpTopics);
            form.paint(&mut fb, theme::theme(Era::Win98), &fonts);
            for size in [16, 32] {
                let icon = program_icon(size);
                assert_eq!((icon.width, icon.height), (size, size));
                assert!(icon.pixels.iter().any(|&p| p >> 24 != 0));
            }
            let mut colors: Vec<u32> = program_icon(32).pixels;
            colors.sort_unstable();
            colors.dedup();
            assert!(colors.len() <= 16, "{} colours", colors.len());
            // The sounds are RIFF waves.
            for cue in [Cue::Click, Cue::Flip, Cue::Good, Cue::Bad, Cue::Win] {
                assert_eq!(&cue.wave()[..4], b"RIFF");
            }
        }
    }
}
