//! The Vista/7 card games' shared skin, measured on Athrio's ISOs
//! (2026-12-19, `rea-games-notes.md`): the four Oberon card games share
//! `CardGames.dll` — a logical canvas of 800x496 (window minimum 640x480,
//! aspect locked), 71x96 cards, four decks (Classic, Hearts, Seasons —
//! the default — and Large Print), five backgrounds (Classic Felt, whose
//! measured centre is #0f913b, is the default), and the same menu tail:
//! Statistics F4, Options F5, Change Appearance F7, Hint H (Hearts has
//! no Hint and no Undo). Layouts below are the measured slot origins in
//! canvas coordinates. All art is drawn by code from these measurements;
//! a local asset pack may supply the person's own extracted art later,
//! never anything committed here.

/// The logical canvas every Vista/7 card game lays out on.
pub const CANVAS_W: i32 = 800;
pub const CANVAS_H: i32 = 496;
/// Card sprite size, the same 71x96 in every era.
pub const CARD_W: i32 = 71;
pub const CARD_H: i32 = 96;
/// How near a dragged card must come to snap (measured `SnapDistance`).
pub const SNAP_DISTANCE: i32 = 35;

/// The four decks Change Appearance offers, in the dialog's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeckStyle {
    Classic,
    Hearts,
    /// The Vista/7 default.
    #[default]
    Seasons,
    LargePrint,
}

impl DeckStyle {
    pub const ALL: [Self; 4] = [Self::Classic, Self::Hearts, Self::Seasons, Self::LargePrint];

    pub fn name(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Hearts => "Hearts",
            Self::Seasons => "Seasons",
            Self::LargePrint => "Large Print",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Hearts => "hearts",
            Self::Seasons => "seasons",
            Self::LargePrint => "large-print",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|deck| deck.word() == word)
    }

    pub fn next(self) -> Self {
        let index = Self::ALL.iter().position(|deck| *deck == self).unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    /// The card back's main colour as drawn by code (the pack's own art
    /// replaces it when the person supplies one).
    pub fn back_color(self) -> u32 {
        match self {
            Self::Classic => 0xFF20_50A0,
            Self::Hearts => 0xFFB0_2040,
            Self::Seasons => 0xFF2E_7D4F,
            Self::LargePrint => 0xFF30_3060,
        }
    }

    /// Large Print's faces carry bigger indices; the windows scale their
    /// rank/suit drawing by this.
    pub fn index_scale(self) -> i32 {
        if self == Self::LargePrint { 2 } else { 1 }
    }
}

/// The five backgrounds Change Appearance offers, in the dialog's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Background {
    /// The default; centre measured #0f913b on the ISO.
    #[default]
    ClassicFelt,
    RedHearts,
    GreenNature,
    RedFelt,
    BrownFelt,
}

impl Background {
    pub const ALL: [Self; 5] = [
        Self::ClassicFelt,
        Self::RedHearts,
        Self::GreenNature,
        Self::RedFelt,
        Self::BrownFelt,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::ClassicFelt => "Classic Felt",
            Self::RedHearts => "Red Hearts",
            Self::GreenNature => "Green Nature",
            Self::RedFelt => "Red Felt",
            Self::BrownFelt => "Brown Felt",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::ClassicFelt => "classic-felt",
            Self::RedHearts => "red-hearts",
            Self::GreenNature => "green-nature",
            Self::RedFelt => "red-felt",
            Self::BrownFelt => "brown-felt",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|bg| bg.word() == word)
    }

    pub fn next(self) -> Self {
        let index = Self::ALL.iter().position(|bg| *bg == self).unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    /// The table colour drawn by code: the measured dominant centre of
    /// each background on the ISO (Classic Felt #0f913b, Nature #4aae30,
    /// Brown Felt #71471d, Red Felt's dark centre #3b0006; Red Hearts is
    /// a deep red of our own between the two reds).
    pub fn color(self) -> u32 {
        match self {
            Self::ClassicFelt => 0xFF0F_913B,
            Self::RedHearts => 0xFF8E_1F2F,
            Self::GreenNature => 0xFF4A_AE30,
            Self::RedFelt => 0xFF3B_0006,
            Self::BrownFelt => 0xFF71_471D,
        }
    }
}

/// One Change Appearance choice: a deck, a background, and whether the
/// game picks both at random each new game (the dialog's checkbox).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Appearance {
    pub deck: DeckStyle,
    pub background: Background,
    pub random: bool,
}

impl Appearance {
    /// The random choice for a seed, when `random` is on.
    pub fn rolled(seed: u64) -> Self {
        Self {
            deck: DeckStyle::ALL[(seed % 4) as usize],
            background: Background::ALL[((seed >> 8) % 5) as usize],
            random: true,
        }
    }

    pub fn to_text(self) -> String {
        format!(
            "deck = {}\r\nbackground = {}\r\nrandom_appearance = {}\r\n",
            self.deck.word(),
            self.background.word(),
            if self.random { "on" } else { "off" }
        )
    }

    /// Reads the three lines back out of a settings text, leaving the
    /// rest of the appearance as it stands.
    pub fn apply_text(&mut self, text: &str) {
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            match (key.trim(), value.trim()) {
                ("deck", value) => {
                    if let Some(deck) = DeckStyle::from_word(value) {
                        self.deck = deck;
                    }
                }
                ("background", value) => {
                    if let Some(background) = Background::from_word(value) {
                        self.background = background;
                    }
                }
                ("random_appearance", value) => self.random = value == "on",
                _ => {}
            }
        }
    }

    /// Whether a settings key is one of ours (for merge-into-file).
    pub fn owns_key(key: &str) -> bool {
        matches!(key, "deck" | "background" | "random_appearance")
    }
}

/// The shared Statistics F4 record: games played/won, win percentage,
/// longest and current streaks, and the five dated high scores — the
/// fields the Vista/7 dialogs show per mode/difficulty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameStatistics {
    pub played: u32,
    pub won: u32,
    pub longest_win_streak: u32,
    pub longest_loss_streak: u32,
    /// Positive: wins in a row; negative: losses in a row.
    pub current_streak: i32,
    /// (score, day number the host supplies) best first, at most five.
    pub high_scores: [(i32, u32); 5],
    pub high_score_count: usize,
}

impl GameStatistics {
    pub fn record(&mut self, won: bool, score: Option<i32>, day: u32) {
        self.played = self.played.saturating_add(1);
        if won {
            self.won = self.won.saturating_add(1);
            self.current_streak = if self.current_streak > 0 { self.current_streak + 1 } else { 1 };
            self.longest_win_streak = self.longest_win_streak.max(self.current_streak as u32);
        } else {
            self.current_streak = if self.current_streak < 0 { self.current_streak - 1 } else { -1 };
            self.longest_loss_streak = self.longest_loss_streak.max((-self.current_streak) as u32);
        }
        if let Some(score) = score {
            let mut entry = (score, day);
            for slot in self.high_scores.iter_mut() {
                if self.high_score_count < 5 || entry.0 > slot.0 {
                    std::mem::swap(slot, &mut entry);
                }
            }
            self.high_score_count = (self.high_score_count + 1).min(5);
        }
    }

    pub fn win_percentage(&self) -> Option<u32> {
        (self.played > 0).then(|| (u64::from(self.won) * 100 / u64::from(self.played)) as u32)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The dialog's lines, in its order.
    pub fn lines(&self) -> Vec<String> {
        let pct = self.win_percentage().map_or("-".to_string(), |p| format!("{p}%"));
        let mut lines = vec![
            format!("Games played: {}", self.played),
            format!("Games won: {}", self.won),
            format!("Win percentage: {pct}"),
            format!("Longest winning streak: {}", self.longest_win_streak),
            format!("Longest losing streak: {}", self.longest_loss_streak),
            format!(
                "Current streak: {} {}",
                self.current_streak.abs(),
                if self.current_streak >= 0 { "won" } else { "lost" }
            ),
        ];
        if self.high_score_count > 0 {
            lines.push("High scores:".to_string());
            for (score, day) in &self.high_scores[..self.high_score_count] {
                lines.push(format!("  {score}  (day {day})"));
            }
        }
        lines
    }
}

/// Measured slot origins on the 800x496 canvas (see module docs).
pub mod layout {
    /// Solitaire: stock, waste, the four foundations, tableau columns.
    pub const SOLITAIRE_STOCK: (i32, i32) = (41, 24);
    pub const SOLITAIRE_WASTE: (i32, i32) = (149, 24);
    pub const SOLITAIRE_FOUNDATIONS_X: [i32; 4] = [365, 473, 581, 689];
    pub const SOLITAIRE_TOP_Y: i32 = 24;
    pub const SOLITAIRE_TABLEAU_Y: i32 = 149;
    pub const SOLITAIRE_PITCH: i32 = 108;
    pub const SOLITAIRE_FACE_UP_STEP: i32 = 23;
    pub const SOLITAIRE_FACE_DOWN_STEP: i32 = 7;

    /// FreeCell: free cells, foundations, cascades.
    pub const FREECELL_CELLS_X: [i32; 4] = [19, 110, 201, 292];
    pub const FREECELL_FOUNDATIONS_X: [i32; 4] = [437, 528, 619, 710];
    pub const FREECELL_TOP_Y: i32 = 23;
    pub const FREECELL_CASCADES_Y: i32 = 150;
    pub const FREECELL_CASCADE_X0: i32 = 63;
    pub const FREECELL_CASCADE_PITCH: i32 = 86;

    /// Spider: ten columns, the stock and the completed suits below.
    pub const SPIDER_X0: i32 = 10;
    pub const SPIDER_PITCH: i32 = 79;
    pub const SPIDER_Y: i32 = 17;
    pub const SPIDER_STOCK: (i32, i32) = (610, 380);
    pub const SPIDER_COMPLETED: (i32, i32) = (110, 380);

    /// Hearts: the four hands' origins and the trick's centre cards.
    pub const HEARTS_HUMAN: (i32, i32) = (230, 380);
    pub const HEARTS_WEST: (i32, i32) = (32, 100);
    pub const HEARTS_NORTH: (i32, i32) = (230, 55);
    pub const HEARTS_EAST: (i32, i32) = (695, 100);
    pub const HEARTS_TRICK: [(i32, i32); 4] = [(370, 244), (306, 207), (370, 158), (434, 207)];
    pub const HEARTS_STEP: i32 = 20;

    /// The opponent names Vista/7 Hearts uses (not Pauline/Michele/Ben).
    pub const HEARTS_NAMES: [&str; 3] = ["West", "North", "East"];
    /// The classic names (95/98/XP).
    pub const HEARTS_CLASSIC_NAMES: [&str; 3] = ["Pauline", "Michele", "Ben"];
}

/// The menu tail the Vista/7 card games share, as (label, key) pairs in
/// menu order; Hearts drops Hint (and Undo, which sits earlier).
pub fn menu_tail(hearts: bool) -> Vec<(&'static str, &'static str)> {
    let mut tail = Vec::new();
    if !hearts {
        tail.push(("Hint", "H"));
    }
    tail.push(("Statistics", "F4"));
    tail.push(("Options", "F5"));
    tail.push(("Change Appearance", "F7"));
    tail
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_measured_vista7_ones() {
        let appearance = Appearance::default();
        assert_eq!(appearance.deck, DeckStyle::Seasons, "Seasons is the default deck");
        assert_eq!(appearance.background, Background::ClassicFelt);
        assert_eq!(appearance.background.color(), 0xFF0F_913B, "Classic Felt centre #0f913b");
        assert_eq!((CANVAS_W, CANVAS_H, CARD_W, CARD_H), (800, 496, 71, 96));
        assert_eq!(DeckStyle::ALL.len(), 4);
        assert_eq!(Background::ALL.len(), 5);
    }

    #[test]
    fn appearance_round_trips_through_settings_text() {
        let mut appearance = Appearance { deck: DeckStyle::LargePrint, background: Background::BrownFelt, random: true };
        let text = appearance.to_text();
        let mut read = Appearance::default();
        read.apply_text(&text);
        assert_eq!(read, appearance);
        appearance.deck = appearance.deck.next();
        assert_eq!(appearance.deck, DeckStyle::Classic, "next wraps");
        assert!(Appearance::owns_key("deck") && !Appearance::owns_key("sound"));
    }

    #[test]
    fn statistics_track_streaks_and_five_high_scores() {
        let mut stats = GameStatistics::default();
        for (won, score) in [(true, 100), (true, 300), (false, 50), (true, 200), (true, 400), (true, 500), (true, 600)] {
            stats.record(won, Some(score), 7);
        }
        assert_eq!((stats.played, stats.won), (7, 6));
        assert_eq!(stats.win_percentage(), Some(85));
        assert_eq!(stats.longest_win_streak, 4);
        assert_eq!(stats.longest_loss_streak, 1);
        assert_eq!(stats.current_streak, 4);
        assert_eq!(stats.high_score_count, 5);
        assert_eq!(stats.high_scores[0].0, 600);
        assert_eq!(stats.high_scores[4].0, 200, "the two lowest fell off");
        stats.reset();
        assert_eq!(stats.played, 0);
    }

    #[test]
    fn measured_layouts_fit_the_canvas() {
        assert_eq!(layout::SOLITAIRE_FOUNDATIONS_X[3] + CARD_W, 760);
        assert_eq!(layout::SPIDER_X0 + 9 * layout::SPIDER_PITCH + CARD_W, 792);
        assert_eq!(layout::FREECELL_FOUNDATIONS_X[3] + CARD_W, 781);
        assert_eq!(layout::HEARTS_NAMES, ["West", "North", "East"]);
        assert_eq!(menu_tail(false).len(), 4);
        assert_eq!(menu_tail(true)[0].0, "Statistics", "Hearts has no Hint");
    }
}
