//! The rules of Hearts as The Microsoft Hearts Network of Windows 95 and 98 plays them against the
//! computer, written from the game's own words (its string table: "You must lead the two of clubs.",
//! "You cannot play a point card on the first trick.", "Hearts has not been broken.") and from
//! playing it on the Reference PCs (decisions.md, "Hearts"). Where the real game was not
//! seen to decide (a hand of nothing but point cards on the first trick, shooting the moon) the
//! public rules of Hearts stand, marked PROVISIONAL.
//!
//! Seats go round the table in the order of play: the person at the bottom, then the players on
//! the left, across and on the right (Pauline, Michele and Ben by default).

use crate::solitaire::game::Suit;

pub const PLAYERS: usize = 4;
pub const HUMAN: usize = 0;
pub const HAND: usize = 13;
/// The game ends when a hand leaves someone at this many points or more.
pub const GAME_OVER_AT: i32 = 100;

/// A card: its suit and its rank, 2 to 14 (jack 11, queen 12, king 13, ace 14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub suit: Suit,
    pub rank: u8,
}

impl Card {
    pub const TWO_OF_CLUBS: Card = Card { suit: Suit::Clubs, rank: 2 };
    pub const QUEEN_OF_SPADES: Card = Card { suit: Suit::Spades, rank: 12 };

    pub const fn new(suit: Suit, rank: u8) -> Card {
        Card { suit, rank }
    }

    /// What taking it costs: a heart 1, the queen of spades 13.
    pub fn points(self) -> i32 {
        if self.suit == Suit::Hearts {
            1
        } else if self == Card::QUEEN_OF_SPADES {
            13
        } else {
            0
        }
    }

    pub fn is_point(self) -> bool {
        self.points() > 0
    }

    /// The card as Solitaire's deck pictures it (ace 1).
    pub fn face(self) -> crate::solitaire::game::Card {
        crate::solitaire::game::Card { suit: self.suit, rank: if self.rank == 14 { 1 } else { self.rank } }
    }

    /// The order the game sorts a hand in: clubs, diamonds, spades, hearts, each low to high
    /// (the order the dealt hands show on the Reference PCs).
    pub fn sort_key(self) -> (u8, u8) {
        let suit = match self.suit {
            Suit::Clubs => 0,
            Suit::Diamonds => 1,
            Suit::Spades => 2,
            Suit::Hearts => 3,
        };
        (suit, self.rank)
    }

    /// The word the status line uses for its suit ("Play a club.").
    pub fn suit_word(suit: Suit) -> &'static str {
        match suit {
            Suit::Clubs => "club",
            Suit::Diamonds => "diamond",
            Suit::Hearts => "heart",
            Suit::Spades => "spade",
        }
    }
}

/// Every card, clubs first.
pub fn deck() -> Vec<Card> {
    Suit::ALL.iter().flat_map(|&suit| (2..=14).map(move |rank| Card { suit, rank })).collect()
}

/// A small random number generator for the deal and the computer players' few random choices:
/// the same seed gives the same game (tests, `BEVEL95_HEARTS_SEED`).
#[derive(Clone, Debug)]
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Random {
        Random(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    pub fn next_u32(&mut self) -> u32 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u32() as usize) % n.max(1)
    }
}

/// Deals the shuffled deck, thirteen cards each, each hand sorted.
pub fn deal(random: &mut Random) -> [Vec<Card>; PLAYERS] {
    let mut cards = deck();
    for i in (1..cards.len()).rev() {
        cards.swap(i, random.below(i + 1));
    }
    let mut hands: [Vec<Card>; PLAYERS] = Default::default();
    for (i, card) in cards.into_iter().enumerate() {
        hands[i % PLAYERS].push(card);
    }
    for hand in &mut hands {
        sort(hand);
    }
    hands
}

pub fn sort(hand: &mut [Card]) {
    hand.sort_by_key(|c| c.sort_key());
}

/// Where the three passed cards go, hand by hand in turn: left, right, across, then a hand kept
/// (the first two seen on the Reference PCs; across and keeping are the game's own words "Pass
/// Across" and the public rules: PROVISIONAL).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Left,
    Right,
    Across,
    Keep,
}

impl Pass {
    pub fn for_hand(hand: usize) -> Pass {
        [Pass::Left, Pass::Right, Pass::Across, Pass::Keep][hand % 4]
    }

    /// The seat `from` passes to.
    pub fn to(self, from: usize) -> usize {
        (from
            + match self {
                Pass::Left => 1,
                Pass::Across => 2,
                Pass::Right => 3,
                Pass::Keep => 0,
            })
            % PLAYERS
    }

    /// The button's words.
    pub fn button(self) -> &'static str {
        match self {
            Pass::Left => "Pass Left",
            Pass::Right => "Pass Right",
            Pass::Across => "Pass Across",
            Pass::Keep => "OK",
        }
    }
}

/// The cards of the trick being played, by seat, and who led it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trick {
    pub leader: usize,
    pub cards: [Option<Card>; PLAYERS],
}

impl Trick {
    pub fn new(leader: usize) -> Trick {
        Trick { leader, cards: [None; PLAYERS] }
    }

    pub fn led(&self) -> Option<Suit> {
        self.cards[self.leader].map(|c| c.suit)
    }

    pub fn count(&self) -> usize {
        self.cards.iter().flatten().count()
    }

    /// Whose turn it is in this trick (the next seat after the last to play).
    pub fn next(&self) -> usize {
        (self.leader + self.count()) % PLAYERS
    }

    pub fn full(&self) -> bool {
        self.count() == PLAYERS
    }

    /// Who takes it: the highest card of the suit led.
    pub fn winner(&self) -> Option<usize> {
        let led = self.led()?;
        (0..PLAYERS)
            .filter(|&s| self.cards[s].is_some_and(|c| c.suit == led))
            .max_by_key(|&s| self.cards[s].map(|c| c.rank))
    }

    pub fn points(&self) -> i32 {
        self.cards.iter().flatten().map(|c| c.points()).sum()
    }

    /// The cards in the order they were played.
    pub fn played(&self) -> Vec<(usize, Card)> {
        (0..PLAYERS).map(|i| (self.leader + i) % PLAYERS).filter_map(|s| self.cards[s].map(|c| (s, c))).collect()
    }
}

/// Why a card may not be played, as the status line says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    LeadTwoOfClubs,
    FollowSuit(Suit),
    NoPointsFirstTrick,
    HeartsNotBroken,
}

impl Refusal {
    pub fn message(self) -> String {
        match self {
            Refusal::LeadTwoOfClubs => "You must lead the two of clubs.".into(),
            Refusal::FollowSuit(suit) => format!("You must follow suit.  Play a {}.", Card::suit_word(suit)),
            Refusal::NoPointsFirstTrick => "You cannot play a point card on the first trick.  Select again.".into(),
            Refusal::HeartsNotBroken => "Hearts has not been broken.  Choose another suit.".into(),
        }
    }
}

/// Whether `card` from `hand` may go on `trick`; `first` is the hand's first trick.
pub fn check(card: Card, hand: &[Card], trick: &Trick, first: bool, broken: bool) -> Result<(), Refusal> {
    match trick.led() {
        None => {
            if first && card != Card::TWO_OF_CLUBS && hand.contains(&Card::TWO_OF_CLUBS) {
                return Err(Refusal::LeadTwoOfClubs);
            }
            // Hearts may be led once broken, or when the hand holds nothing else (PROVISIONAL).
            if card.suit == Suit::Hearts && !broken && hand.iter().any(|c| c.suit != Suit::Hearts) {
                return Err(Refusal::HeartsNotBroken);
            }
            Ok(())
        }
        Some(led) => {
            if card.suit != led && hand.iter().any(|c| c.suit == led) {
                return Err(Refusal::FollowSuit(led));
            }
            // No points on the first trick, unless the hand holds nothing else (PROVISIONAL).
            if first && card.is_point() && hand.iter().any(|c| !c.is_point()) {
                return Err(Refusal::NoPointsFirstTrick);
            }
            Ok(())
        }
    }
}

/// The cards of `hand` that may be played now.
pub fn legal(hand: &[Card], trick: &Trick, first: bool, broken: bool) -> Vec<Card> {
    hand.iter().copied().filter(|&c| check(c, hand, trick, first, broken).is_ok()).collect()
}

/// The points each seat scores for a hand from the points it took: who took all 26 scores none
/// and everyone else 26 (shooting the moon; measured 2026-12-19: shooter 0, each other +26, no -26 option).
pub fn hand_score(taken: [i32; PLAYERS]) -> [i32; PLAYERS] {
    if let Some(shooter) = (0..PLAYERS).find(|&s| taken[s] == 26) {
        std::array::from_fn(|s| if s == shooter { 0 } else { 26 })
    } else {
        taken
    }
}

/// A person's place by total (lowest first; ties share the better place).
pub fn place(totals: [i32; PLAYERS], seat: usize) -> usize {
    totals.iter().filter(|&&t| t < totals[seat]).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deal_gives_thirteen_sorted_cards_each_and_every_card_once() {
        let hands = deal(&mut Random::new(7));
        let mut all: Vec<Card> = hands.iter().flatten().copied().collect();
        assert!(hands.iter().all(|h| h.len() == HAND));
        assert!(hands.iter().all(|h| h.windows(2).all(|w| w[0].sort_key() < w[1].sort_key())));
        all.sort_by_key(|c| c.sort_key());
        all.dedup();
        assert_eq!(all.len(), 52);
        assert_eq!(deal(&mut Random::new(7)), hands, "the same seed deals the same");
    }

    #[test]
    fn passing_goes_left_right_across_then_keeps() {
        assert_eq!(Pass::for_hand(0).to(HUMAN), 1);
        assert_eq!(Pass::for_hand(1).to(HUMAN), 3);
        assert_eq!(Pass::for_hand(2).to(HUMAN), 2);
        assert_eq!(Pass::for_hand(3), Pass::Keep);
        assert_eq!(Pass::for_hand(4), Pass::Left);
        assert_eq!(Pass::for_hand(1).button(), "Pass Right");
    }

    #[test]
    fn the_rules_refuse_with_the_games_own_words() {
        let c = |s, r| Card::new(s, r);
        let hand = vec![Card::TWO_OF_CLUBS, c(Suit::Hearts, 5), c(Suit::Spades, 12)];
        let empty = Trick::new(0);
        assert_eq!(check(c(Suit::Hearts, 5), &hand, &empty, true, false), Err(Refusal::LeadTwoOfClubs));
        assert_eq!(Refusal::LeadTwoOfClubs.message(), "You must lead the two of clubs.");
        let mut led = Trick::new(3);
        led.cards[3] = Some(Card::TWO_OF_CLUBS);
        let void = vec![c(Suit::Hearts, 5), Card::QUEEN_OF_SPADES, c(Suit::Diamonds, 9)];
        assert_eq!(check(c(Suit::Hearts, 5), &void, &led, true, false), Err(Refusal::NoPointsFirstTrick));
        assert_eq!(check(Card::QUEEN_OF_SPADES, &void, &led, true, false), Err(Refusal::NoPointsFirstTrick));
        assert!(check(c(Suit::Diamonds, 9), &void, &led, true, false).is_ok());
        let clubs = vec![c(Suit::Clubs, 10), c(Suit::Hearts, 3)];
        assert_eq!(check(c(Suit::Hearts, 3), &clubs, &led, false, false), Err(Refusal::FollowSuit(Suit::Clubs)));
        assert_eq!(Refusal::FollowSuit(Suit::Clubs).message(), "You must follow suit.  Play a club.");
        let lead = vec![c(Suit::Hearts, 3), c(Suit::Clubs, 4)];
        assert_eq!(check(c(Suit::Hearts, 3), &lead, &Trick::new(0), false, false), Err(Refusal::HeartsNotBroken));
        assert!(check(c(Suit::Hearts, 3), &lead, &Trick::new(0), false, true).is_ok());
        assert!(check(c(Suit::Hearts, 3), &[c(Suit::Hearts, 3)], &Trick::new(0), false, false).is_ok());
    }

    #[test]
    fn the_highest_card_of_the_suit_led_takes_the_trick_and_the_moon_costs_the_others() {
        let mut t = Trick::new(1);
        t.cards = [
            Some(Card::new(Suit::Hearts, 14)),
            Some(Card::new(Suit::Clubs, 5)),
            Some(Card::new(Suit::Clubs, 13)),
            Some(Card::QUEEN_OF_SPADES),
        ];
        assert_eq!(t.winner(), Some(2));
        assert_eq!(t.points(), 14);
        assert_eq!(hand_score([0, 26, 0, 0]), [26, 0, 26, 26]);
        assert_eq!(hand_score([2, 7, 4, 13]), [2, 7, 4, 13], "the first hand seen on 98");
        assert_eq!(place([2, 7, 4, 13], 0), 0);
        assert_eq!(place([2, 7, 4, 13], 3), 3);
    }
}
