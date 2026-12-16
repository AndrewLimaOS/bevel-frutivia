//! Mahjong Titans, native logic: the tile set, the free-tile rule, a deal
//! that is solvable by construction, undo (`Board::put_back`) and a shuffle
//! of the tiles left that keeps the board clearable. The window and its own
//! tile art are [`window`] at the end of this file.
//!
//! Coordinates are in half-tiles: a tile occupies 2×2 units at `(x, y, z)`,
//! so upper layers can sit offset by half a tile, as in the classic layouts.
//! A tile is *free* when nothing overlaps it from the layer above and at
//! least one of its long sides (left or right) is open.
//!
//! Deals are built backwards: starting from the full layout, repeatedly
//! take two free tiles away and give them a matching pair of faces. That
//! removal order, replayed on the dealt board, is a solution, so every
//! deal can be cleared —
//! unlike a shuffled deal, which is usually impossible. The solution is
//! kept on the board for tests, hints and a future "show solution" cheat.
//!
//! The logic above [`window`] depends on nothing else in the crate.

/// The face of a tile. The classic 144-tile set: three suits of 1–9, four
/// winds and three dragons (four copies each), plus four flowers and four
/// seasons (one each, but any flower matches any flower, same for seasons).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TileKind {
    Dots(u8),
    Bamboo(u8),
    Characters(u8),
    Wind(u8),
    Dragon(u8),
    Flower(u8),
    Season(u8),
}

impl TileKind {
    /// Can these two faces be removed as a pair?
    pub fn matches(self, other: TileKind) -> bool {
        match (self, other) {
            (TileKind::Flower(_), TileKind::Flower(_)) => true,
            (TileKind::Season(_), TileKind::Season(_)) => true,
            _ => self == other,
        }
    }
}

/// Where a tile sits, in half-tile units; `z` is the layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// One placed tile. `None` slots in the board are already removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub kind: TileKind,
    pub pos: Pos,
}

/// Why a pair removal was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoveError {
    /// Same tile twice, out of range, or already removed.
    NotTwoTiles,
    /// The faces do not match.
    FacesDiffer,
    /// One of the tiles is covered or boxed in on both sides.
    NotFree,
}

/// A dealt board.
#[derive(Clone, Debug)]
pub struct Board {
    tiles: Vec<Option<Tile>>,
    /// Removal order that clears the board, as index pairs.
    solution: Vec<(usize, usize)>,
}

/// The default layout: a stepped pyramid of 144 tiles
/// (80 + 48 + 12 + 4), each layer centred and offset by half a tile.
/// Original to Bevel Frutivia; the Titans layouts come with the window.
pub fn pyramid_layout() -> Vec<Pos> {
    let mut layout = Vec::with_capacity(144);
    // (columns, rows, x offset, y offset) per layer, in half-tiles.
    for (z, (cols, rows, ox, oy)) in [
        (10, 8, 0, 0),
        (8, 6, 3, 3),
        (4, 3, 7, 6),
        (2, 2, 9, 7),
    ]
    .into_iter()
    .enumerate()
    {
        for row in 0..rows {
            for col in 0..cols {
                layout.push(Pos {
                    x: ox + col * 2,
                    y: oy + row * 2,
                    z: z as i32,
                });
            }
        }
    }
    layout
}

/// Small deterministic PRNG (xorshift64*): deals must be reproducible from
/// a seed for tests and for a future "game number" feature, like FreeCell's.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}

/// The 72 pair faces of a full set, before shuffling. Flowers and seasons
/// appear as two pairs each; their distinct faces are handed out at deal
/// time so all four of each show up exactly once.
fn pair_faces() -> Vec<TileKind> {
    let mut faces = Vec::with_capacity(72);
    for rank in 1..=9 {
        for make in [TileKind::Dots, TileKind::Bamboo, TileKind::Characters] {
            faces.push(make(rank));
            faces.push(make(rank));
        }
    }
    for wind in 0..4 {
        faces.push(TileKind::Wind(wind));
        faces.push(TileKind::Wind(wind));
    }
    for dragon in 0..3 {
        faces.push(TileKind::Dragon(dragon));
        faces.push(TileKind::Dragon(dragon));
    }
    faces.push(TileKind::Flower(0));
    faces.push(TileKind::Flower(0));
    faces.push(TileKind::Season(0));
    faces.push(TileKind::Season(0));
    faces
}

fn overlaps(a: Pos, b: Pos) -> bool {
    (a.x - b.x).abs() < 2 && (a.y - b.y).abs() < 2
}

/// Is the tile at `index` free among the tiles still present in `present`?
fn is_free_in(present: &[Option<Pos>], index: usize) -> bool {
    let Some(pos) = present[index] else {
        return false;
    };
    let mut blocked_left = false;
    let mut blocked_right = false;
    for (i, other) in present.iter().enumerate() {
        if i == index {
            continue;
        }
        let Some(other) = other else { continue };
        if other.z == pos.z + 1 && overlaps(pos, *other) {
            return false; // covered from above
        }
        if other.z == pos.z && (pos.y - other.y).abs() < 2 {
            if other.x == pos.x - 2 {
                blocked_left = true;
            }
            if other.x == pos.x + 2 {
                blocked_right = true;
            }
        }
    }
    !blocked_left || !blocked_right
}

impl Board {
    /// Deal the pyramid layout from `seed`. Always solvable; see the
    /// module docs for how. Same seed, same deal.
    pub fn deal(seed: u64) -> Board {
        Board::deal_layout(&pyramid_layout(), seed)
            .expect("the pyramid layout always deals")
    }

    /// Deal any even-sized layout from `seed`, or `None` when the layout
    /// cannot be taken apart pair by pair (odd count, or a shape whose
    /// free tiles run out before the board is empty, after many retries).
    pub fn deal_layout(layout: &[Pos], seed: u64) -> Option<Board> {
        if layout.len() % 2 != 0 || layout.len() / 2 > pair_faces().len() {
            return None;
        }
        // Reverse removal can paint itself into a corner on some shapes;
        // retrying with the next seed stream makes that vanishingly rare,
        // and the pyramid has never needed more than a handful.
        for attempt in 0..256u64 {
            let mut rng = Rng(seed ^ attempt.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            if let Some(board) = Board::try_deal(layout, &mut rng) {
                return Some(board);
            }
        }
        None
    }

    fn try_deal(layout: &[Pos], rng: &mut Rng) -> Option<Board> {
        let mut faces = pair_faces();
        rng.shuffle(&mut faces);
        faces.truncate(layout.len() / 2);

        let mut present: Vec<Option<Pos>> = layout.iter().copied().map(Some).collect();
        let mut kinds: Vec<Option<TileKind>> = vec![None; layout.len()];
        let mut removal_order = Vec::with_capacity(layout.len() / 2);
        let mut next_flower = 0u8;
        let mut next_season = 0u8;

        for face in faces {
            let free: Vec<usize> = (0..layout.len())
                .filter(|&i| is_free_in(&present, i))
                .collect();
            if free.len() < 2 {
                return None;
            }
            let a = free[rng.below(free.len())];
            let mut b = free[rng.below(free.len())];
            while b == a {
                b = free[rng.below(free.len())];
            }
            // Flowers/seasons: distinct faces that still match each other.
            let (kind_a, kind_b) = match face {
                TileKind::Flower(_) => {
                    let pair = (
                        TileKind::Flower(next_flower),
                        TileKind::Flower(next_flower + 1),
                    );
                    next_flower += 2;
                    pair
                }
                TileKind::Season(_) => {
                    let pair = (
                        TileKind::Season(next_season),
                        TileKind::Season(next_season + 1),
                    );
                    next_season += 2;
                    pair
                }
                other => (other, other),
            };
            kinds[a] = Some(kind_a);
            kinds[b] = Some(kind_b);
            present[a] = None;
            present[b] = None;
            removal_order.push((a, b));
        }

        Some(Board {
            tiles: layout
                .iter()
                .zip(kinds)
                .map(|(&pos, kind)| kind.map(|kind| Tile { kind, pos }))
                .collect(),
            solution: removal_order,
        })
    }

    /// All slots; `None` means the tile was already removed.
    pub fn tiles(&self) -> &[Option<Tile>] {
        &self.tiles
    }

    pub fn remaining(&self) -> usize {
        self.tiles.iter().filter(|t| t.is_some()).count()
    }

    pub fn is_cleared(&self) -> bool {
        self.remaining() == 0
    }

    /// Indices of the tiles that can be taken right now.
    pub fn free_tiles(&self) -> Vec<usize> {
        let present: Vec<Option<Pos>> = self
            .tiles
            .iter()
            .map(|t| t.map(|tile| tile.pos))
            .collect();
        (0..self.tiles.len())
            .filter(|&i| is_free_in(&present, i))
            .collect()
    }

    pub fn is_free(&self, index: usize) -> bool {
        index < self.tiles.len() && self.free_tiles().contains(&index)
    }

    /// Every removable pair right now (for hints and stuck detection).
    pub fn available_moves(&self) -> Vec<(usize, usize)> {
        let free = self.free_tiles();
        let mut moves = Vec::new();
        for (n, &a) in free.iter().enumerate() {
            for &b in &free[n + 1..] {
                let (ta, tb) = (self.tiles[a].unwrap(), self.tiles[b].unwrap());
                if ta.kind.matches(tb.kind) {
                    moves.push((a, b));
                }
            }
        }
        moves
    }

    /// Tiles remain but no pair can move: the player must shuffle or undo
    /// (both belong to the future window, not to this logic).
    pub fn is_stuck(&self) -> bool {
        !self.is_cleared() && self.available_moves().is_empty()
    }

    /// Remove a matching free pair.
    pub fn remove_pair(&mut self, a: usize, b: usize) -> Result<(), RemoveError> {
        if a == b || a >= self.tiles.len() || b >= self.tiles.len() {
            return Err(RemoveError::NotTwoTiles);
        }
        let (Some(ta), Some(tb)) = (self.tiles[a], self.tiles[b]) else {
            return Err(RemoveError::NotTwoTiles);
        };
        if !ta.kind.matches(tb.kind) {
            return Err(RemoveError::FacesDiffer);
        }
        if !self.is_free(a) || !self.is_free(b) {
            return Err(RemoveError::NotFree);
        }
        self.tiles[a] = None;
        self.tiles[b] = None;
        Ok(())
    }

    /// Puts a removed tile back in its slot (the window's undo). False when
    /// the slot is out of range or already holds a tile.
    pub fn put_back(&mut self, index: usize, tile: Tile) -> bool {
        match self.tiles.get_mut(index) {
            Some(slot @ None) => {
                *slot = Some(tile);
                true
            }
            _ => false,
        }
    }

    /// Rearranges the faces of the tiles still on the board, as Mahjong
    /// Titans' Shuffle does when no pair can move. The positions and the
    /// multiset of faces stay; the new arrangement is built backwards like
    /// a deal, so the board can still be cleared and [`Board::solution`]
    /// names an order that does it. False (board unchanged) when the
    /// remaining shape cannot be taken apart pair by pair.
    pub fn shuffle(&mut self, seed: u64) -> bool {
        let remaining: Vec<usize> = (0..self.tiles.len()).filter(|&i| self.tiles[i].is_some()).collect();
        if remaining.len() < 2 || remaining.len() % 2 != 0 {
            return false;
        }
        // The faces left, paired up: identical faces together, flowers with
        // flowers and seasons with seasons (removing pairs keeps every
        // group even, so this always pairs cleanly).
        let mut kinds: Vec<TileKind> = remaining.iter().map(|&i| self.tiles[i].unwrap().kind).collect();
        kinds.sort_by_key(|kind| match kind {
            TileKind::Dots(n) => (0, *n),
            TileKind::Bamboo(n) => (1, *n),
            TileKind::Characters(n) => (2, *n),
            TileKind::Wind(n) => (3, *n),
            TileKind::Dragon(n) => (4, *n),
            TileKind::Flower(_) => (5, 0),
            TileKind::Season(_) => (6, 0),
        });
        let mut pairs: Vec<(TileKind, TileKind)> = Vec::with_capacity(kinds.len() / 2);
        for pair in kinds.chunks_exact(2) {
            if !pair[0].matches(pair[1]) {
                return false;
            }
            pairs.push((pair[0], pair[1]));
        }
        for attempt in 0..256u64 {
            let mut rng = Rng(seed ^ attempt.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let mut faces = pairs.clone();
            rng.shuffle(&mut faces);
            let mut present: Vec<Option<Pos>> =
                self.tiles.iter().map(|t| t.map(|tile| tile.pos)).collect();
            let mut assigned: Vec<Option<TileKind>> = vec![None; self.tiles.len()];
            let mut order = Vec::with_capacity(faces.len());
            let mut ok = true;
            for (kind_a, kind_b) in faces {
                let free: Vec<usize> =
                    remaining.iter().copied().filter(|&i| is_free_in(&present, i)).collect();
                if free.len() < 2 {
                    ok = false;
                    break;
                }
                let a = free[rng.below(free.len())];
                let mut b = free[rng.below(free.len())];
                while b == a {
                    b = free[rng.below(free.len())];
                }
                assigned[a] = Some(kind_a);
                assigned[b] = Some(kind_b);
                present[a] = None;
                present[b] = None;
                order.push((a, b));
            }
            if ok {
                for &i in &remaining {
                    self.tiles[i].as_mut().unwrap().kind = assigned[i].unwrap();
                }
                self.solution = order;
                return true;
            }
        }
        false
    }

    /// One removal order that clears the board, from the deal construction.
    /// For tests, hints and a future cheat; not a promise about the
    /// player's current position once they have moved differently.
    pub fn solution(&self) -> &[(usize, usize)] {
        &self.solution
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn pyramid_has_144_tiles_in_four_layers() {
        let layout = pyramid_layout();
        assert_eq!(layout.len(), 144);
        for (z, count) in [(0, 80), (1, 48), (2, 12), (3, 4)] {
            assert_eq!(layout.iter().filter(|p| p.z == z).count(), count);
        }
    }

    #[test]
    fn deal_uses_the_full_classic_set() {
        let board = Board::deal(42);
        assert_eq!(board.remaining(), 144);
        let mut counts: HashMap<TileKind, usize> = HashMap::new();
        for tile in board.tiles().iter().flatten() {
            *counts.entry(tile.kind).or_default() += 1;
        }
        // 34 kinds × 4 copies + 4 flowers + 4 seasons, each once.
        assert_eq!(counts.len(), 34 + 4 + 4);
        for (kind, count) in counts {
            let expected = match kind {
                TileKind::Flower(_) | TileKind::Season(_) => 1,
                _ => 4,
            };
            assert_eq!(count, expected, "{kind:?}");
        }
    }

    #[test]
    fn every_deal_is_solvable_by_its_solution() {
        for seed in [1, 2, 3, 42, 1_000, u64::MAX] {
            let mut board = Board::deal(seed);
            assert_eq!(board.solution().len(), 72);
            for &(a, b) in &board.solution().to_vec() {
                board
                    .remove_pair(a, b)
                    .unwrap_or_else(|e| panic!("seed {seed}: pair ({a}, {b}) refused: {e:?}"));
            }
            assert!(board.is_cleared(), "seed {seed}");
        }
    }

    #[test]
    fn same_seed_same_deal() {
        let kinds = |seed| {
            Board::deal(seed)
                .tiles()
                .iter()
                .map(|t| t.map(|tile| tile.kind))
                .collect::<Vec<_>>()
        };
        assert_eq!(kinds(7), kinds(7));
        assert_ne!(kinds(7), kinds(8));
    }

    #[test]
    fn free_rule_cover_and_sides() {
        // A row of three, one tile covering the middle from above.
        let layout = [
            Pos { x: 0, y: 0, z: 0 },
            Pos { x: 2, y: 0, z: 0 },
            Pos { x: 4, y: 0, z: 0 },
            Pos { x: 2, y: 0, z: 1 },
        ];
        let board = Board::deal_layout(&layout, 5).unwrap();
        assert!(board.is_free(0), "left end has an open side");
        assert!(!board.is_free(1), "covered and boxed in");
        assert!(board.is_free(2), "right end has an open side");
        assert!(board.is_free(3), "top tile is free");
    }

    #[test]
    fn remove_pair_refuses_bad_moves() {
        let mut board = Board::deal(9);
        assert_eq!(board.remove_pair(0, 0), Err(RemoveError::NotTwoTiles));
        assert_eq!(board.remove_pair(0, 999), Err(RemoveError::NotTwoTiles));

        let free = board.free_tiles();
        let differing = free.iter().copied().find(|&i| {
            !board.tiles()[i]
                .unwrap()
                .kind
                .matches(board.tiles()[free[0]].unwrap().kind)
        });
        if let Some(other) = differing {
            assert_eq!(
                board.remove_pair(free[0], other),
                Err(RemoveError::FacesDiffer)
            );
        }

        // A covered tile cannot move even with its matching partner free:
        // replay the solution until some pair is refused for freedom, or
        // check the centre of the bottom layer directly.
        let buried = board
            .tiles()
            .iter()
            .position(|t| t.is_some_and(|tile| tile.pos == Pos { x: 8, y: 6, z: 0 }))
            .unwrap();
        assert!(!board.is_free(buried));
        let partner = board
            .tiles()
            .iter()
            .position(|t| {
                t.is_some_and(|tile| {
                    tile.kind.matches(board.tiles()[buried].unwrap().kind)
                })
            })
            .unwrap();
        if partner != buried {
            assert_eq!(
                board.remove_pair(buried, partner),
                Err(RemoveError::NotFree)
            );
        }
    }

    #[test]
    fn flowers_and_seasons_match_across_faces() {
        assert!(TileKind::Flower(0).matches(TileKind::Flower(3)));
        assert!(TileKind::Season(1).matches(TileKind::Season(2)));
        assert!(!TileKind::Flower(0).matches(TileKind::Season(0)));
        assert!(!TileKind::Dots(1).matches(TileKind::Dots(2)));
        assert!(TileKind::Wind(2).matches(TileKind::Wind(2)));
    }

    #[test]
    fn odd_or_impossible_layouts_are_refused() {
        assert!(Board::deal_layout(&[Pos { x: 0, y: 0, z: 0 }], 1).is_none());
        // Two tiles stacked exactly: the bottom one can never be taken
        // first, but the pair still deals (top first in construction is
        // impossible: only one free tile at the start).
        let stacked = [Pos { x: 0, y: 0, z: 0 }, Pos { x: 0, y: 0, z: 1 }];
        assert!(Board::deal_layout(&stacked, 1).is_none());
    }

    #[test]
    fn shuffle_keeps_the_faces_and_stays_clearable_and_put_back_undoes() {
        let mut board = Board::deal(11);
        // Play a few solution pairs, then shuffle what is left.
        let opening: Vec<(usize, usize)> = board.solution()[..10].to_vec();
        for &(a, b) in &opening {
            board.remove_pair(a, b).unwrap();
        }
        let mut faces_before: Vec<String> =
            board.tiles().iter().flatten().map(|t| format!("{:?}", t.kind)).collect();
        faces_before.sort();
        assert!(board.shuffle(99));
        let mut faces_after: Vec<String> =
            board.tiles().iter().flatten().map(|t| format!("{:?}", t.kind)).collect();
        faces_after.sort();
        assert_eq!(faces_before, faces_after, "the same faces, rearranged");
        assert_eq!(board.remaining(), 124);
        // The new solution clears the shuffled board.
        for &(a, b) in &board.solution().to_vec() {
            board.remove_pair(a, b).unwrap();
        }
        assert!(board.is_cleared());
        assert!(!board.shuffle(1), "nothing left to shuffle");

        // put_back is undo: a removed pair returns whole.
        let mut board = Board::deal(3);
        let (a, b) = board.solution()[0];
        let (ta, tb) = (board.tiles()[a].unwrap(), board.tiles()[b].unwrap());
        board.remove_pair(a, b).unwrap();
        assert!(board.put_back(a, ta));
        assert!(!board.put_back(a, ta), "the slot is taken again");
        assert!(board.put_back(b, tb));
        assert_eq!(board.remaining(), 144);
        assert!(!board.put_back(999, ta));
    }

    #[test]
    fn fresh_deal_always_has_a_move() {
        for seed in 0..50 {
            let board = Board::deal(seed);
            assert!(!board.available_moves().is_empty(), "seed {seed}");
            assert!(!board.is_stuck(), "seed {seed}");
        }
    }
}

// ---------------------------------------------------------------------------
// The window: Mahjong Titans as a program of the classic looks. The tile
// faces are our own drawn art (dots, bamboo, characters, winds, dragons,
// flowers and seasons as shapes and letters, no Microsoft pictures). The
// Windows host (`programs/mahjong`) opens it, feeds it the clock and keeps
// its settings file.
// ---------------------------------------------------------------------------

pub mod window {
    use super::{Board, Tile, TileKind};
    use crate::fb::{Framebuffer, Icon, Rect};
    use crate::kit::{self, Button, Effect, Form, Key, Mods, Press};
    use crate::paint::{Mark, Menu, MenuEntry};
    use crate::text::Fonts;
    use crate::theme::{Era, Theme, rgb};
    use crate::window::{self, ButtonLook, Frame, TitleButton, TitleLook};

    pub const TITLE: &str = "Mahjong Titans";
    pub const MENUS: [&str; 2] = ["&Game", "&Help"];

    const TILE_W: i32 = 42;
    const TILE_H: i32 = 54;
    /// Each layer sits this far up and left of the one under it, so the
    /// edges of the tiles below show.
    const LAYER: i32 = 3;
    const BOARD: Rect = Rect::new(window::FRAME, window::CLIENT_Y_WITH_MENU, 444, 448);
    const STATUS_H: i32 = 18;
    pub const SIZE: (i32, i32) = (BOARD.w + 2 * window::FRAME, BOARD.bottom() + STATUS_H + window::FRAME);
    const TABLE: u32 = 0xFF14_5C46;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Command {
        NewGame,
        Undo,
        Hint,
        Shuffle,
        Statistics,
        Sound,
        Exit,
        HelpTopics,
        About,
    }

    impl Command {
        fn label(self) -> &'static str {
            match self {
                Self::NewGame => "&New Game\tF2",
                Self::Undo => "&Undo\tCtrl+Z",
                Self::Hint => "&Hint\tH",
                Self::Shuffle => "S&huffle\tS",
                Self::Statistics => "S&tatistics...",
                Self::Sound => "S&ound",
                Self::Exit => "E&xit",
                Self::HelpTopics => "&Help Topics\tF1",
                Self::About => "&About Mahjong Titans",
            }
        }
    }

    const GAME_MENU: &[Option<Command>] = &[
        Some(Command::NewGame),
        None,
        Some(Command::Undo),
        Some(Command::Hint),
        Some(Command::Shuffle),
        None,
        Some(Command::Statistics),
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

    pub fn command_at(menu: usize, row: usize) -> Option<Command> {
        entries(menu).get(row).copied().flatten()
    }

    /// Short, soft synthesized tones of our own; the host plays them.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Cue {
        Select,
        Remove,
        Refused,
        Shuffle,
        Win,
    }

    impl Cue {
        pub fn wave(self) -> &'static [u8] {
            static SELECT: [u8; 44 + 1103] = melody(&[(784, 50)]);
            static REMOVE: [u8; 44 + 2646] = melody(&[(659, 55), (988, 65)]);
            static REFUSED: [u8; 44 + 1985] = melody(&[(196, 90)]);
            static SHUFFLE: [u8; 44 + 4410] = melody(&[(523, 50), (587, 50), (659, 50), (784, 50)]);
            static WIN: [u8; 44 + 11025] = melody(&[(523, 110), (659, 110), (784, 110), (1047, 170)]);
            match self {
                Self::Select => &SELECT,
                Self::Remove => &REMOVE,
                Self::Refused => &REFUSED,
                Self::Shuffle => &SHUFFLE,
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

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Event {
        Cue(Cue),
        SettingsChanged,
    }

    /// What the program remembers between runs.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Statistics {
        pub played: u32,
        pub won: u32,
        pub best_seconds: Option<u32>,
        pub current_streak: i32,
        pub best_streak: u32,
    }

    impl Statistics {
        pub fn record_win(&mut self, seconds: u32) {
            self.played = self.played.saturating_add(1);
            self.won = self.won.saturating_add(1);
            if self.best_seconds.is_none_or(|best| seconds < best) {
                self.best_seconds = Some(seconds);
            }
            self.current_streak = if self.current_streak > 0 { self.current_streak.saturating_add(1) } else { 1 };
            self.best_streak = self.best_streak.max(self.current_streak as u32);
        }
        pub fn record_loss(&mut self) {
            self.played = self.played.saturating_add(1);
            self.current_streak = if self.current_streak < 0 { self.current_streak.saturating_sub(1) } else { -1 };
        }
        pub fn win_percentage(&self) -> Option<u32> {
            (self.played > 0).then(|| (u64::from(self.won) * 100 / u64::from(self.played)) as u32)
        }
        pub fn to_text(&self) -> String {
            let mut out = String::from("# Mahjong Titans statistics.\r\n");
            out.push_str(&format!("played = {}\r\n", self.played));
            out.push_str(&format!("won = {}\r\n", self.won));
            if let Some(seconds) = self.best_seconds {
                out.push_str(&format!("best_seconds = {seconds}\r\n"));
            }
            out.push_str(&format!("current_streak = {}\r\n", self.current_streak));
            out.push_str(&format!("best_streak = {}\r\n", self.best_streak));
            out
        }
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

    /// The program's own picture: a tile with a bamboo shoot on the table.
    pub fn program_icon(size: i32) -> Icon {
        let mut fb = Framebuffer::new(32, 32, 0);
        fb.fill(Rect::new(1, 1, 30, 30), TABLE);
        fb.frame(Rect::new(1, 1, 30, 30), rgb(0x0a3d2c), rgb(0x0a3d2c));
        fb.fill(Rect::new(9, 3, 15, 26), rgb(0x8a7a5a));
        fb.fill(Rect::new(8, 2, 15, 26), rgb(0xfff6dd));
        fb.frame(Rect::new(8, 2, 15, 26), rgb(0x555555), rgb(0x555555));
        bamboo_stick(&mut fb, 15, 6, 18, rgb(0x1a7a3a));
        disc(&mut fb, 15, 5, 2, rgb(0xc02020));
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

    fn ring(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, color: u32, paper: u32) {
        disc(fb, cx, cy, r, color);
        disc(fb, cx, cy, (r - 2).max(1), paper);
        disc(fb, cx, cy, 1, color);
    }

    /// One bamboo stick, `h` tall, centred on x.
    fn bamboo_stick(fb: &mut Framebuffer, cx: i32, top: i32, h: i32, color: u32) {
        fb.fill(Rect::new(cx - 2, top, 5, h), color);
        fb.fill(Rect::new(cx - 2, top + h / 3, 5, 2), rgb(0x0d4d24));
        fb.fill(Rect::new(cx - 2, top + 2 * h / 3, 5, 2), rgb(0x0d4d24));
        fb.set(cx, top - 1, color);
        fb.set(cx, top + h, color);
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
        Won,
    }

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
                _ => None,
            }
        }
    }

    pub struct MahjongWindow {
        pub era: Era,
        pub board: Board,
        pub stats: Statistics,
        pub sound: bool,
        menus: MenuBar,
        active: bool,
        pressed: Option<Part>,
        selected: Option<usize>,
        hint: Option<(usize, usize)>,
        undo: Vec<(usize, Tile, usize, Tile)>,
        seconds: u32,
        started: bool,
        recorded: bool,
        shuffles: u64,
        overlay: Option<Overlay>,
        events: Vec<Event>,
        icon: Icon,
    }

    /// Where a tile's face sits in the window.
    fn tile_rect(tile: Tile) -> Rect {
        Rect::new(
            BOARD.x + 12 + tile.pos.x * (TILE_W / 2) - tile.pos.z * LAYER,
            BOARD.y + 10 + tile.pos.y * (TILE_H / 2) - tile.pos.z * LAYER,
            TILE_W,
            TILE_H,
        )
    }

    impl MahjongWindow {
        pub fn new(era: Era, seed: u64, stats: Statistics, sound: bool) -> Self {
            Self {
                era,
                board: Board::deal(seed),
                stats,
                sound,
                menus: MenuBar::default(),
                active: true,
                pressed: None,
                selected: None,
                hint: None,
                undo: Vec::new(),
                seconds: 0,
                started: false,
                recorded: false,
                shuffles: 0,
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

        pub fn settings_merged_into(&self, existing: &str) -> String {
            const OURS: [&str; 6] = ["played", "won", "best_seconds", "current_streak", "best_streak", "sound"];
            let mut out = String::new();
            for line in existing.lines() {
                let key = line.split('=').next().map(str::trim).unwrap_or("");
                if !line.starts_with('#') && !OURS.contains(&key) && !line.trim().is_empty() {
                    out.push_str(line);
                    out.push_str("\r\n");
                }
            }
            out.push_str(&self.stats.to_text());
            out.push_str(if self.sound { "sound = on\r\n" } else { "sound = off\r\n" });
            out
        }

        pub fn apply_settings(&mut self, text: &str) {
            self.stats = Statistics::parse(text);
            for line in text.lines() {
                let Some((key, value)) = line.split_once('=') else { continue };
                match (key.trim(), value.trim()) {
                    ("sound", "off") => self.sound = false,
                    ("sound", "on") => self.sound = true,
                    _ => {}
                }
            }
        }

        pub fn new_game(&mut self, seed: u64) {
            if self.started && !self.board.is_cleared() && !self.recorded {
                self.stats.record_loss();
                self.events.push(Event::SettingsChanged);
            }
            self.board = Board::deal(seed);
            self.selected = None;
            self.hint = None;
            self.undo.clear();
            self.seconds = 0;
            self.started = false;
            self.recorded = false;
            self.overlay = None;
        }

        pub fn tick_second(&mut self) -> bool {
            if self.started && !self.board.is_cleared() {
                self.seconds = self.seconds.saturating_add(1);
                return true;
            }
            false
        }

        pub fn clock_running(&self) -> bool {
            self.started && !self.board.is_cleared()
        }

        pub fn undo(&mut self) -> bool {
            let Some((a, ta, b, tb)) = self.undo.pop() else { return false };
            self.board.put_back(a, ta);
            self.board.put_back(b, tb);
            self.selected = None;
            self.hint = None;
            if matches!(self.overlay, Some(Overlay::Won)) {
                self.overlay = None;
            }
            true
        }

        pub fn hint(&mut self) -> bool {
            self.hint = self.board.available_moves().first().copied();
            self.hint.is_some()
        }

        pub fn shuffle(&mut self) -> bool {
            self.shuffles = self.shuffles.wrapping_add(1);
            let seed = self.shuffles.wrapping_mul(0x9E37_79B9)
                ^ u64::from(self.seconds)
                ^ (self.board.remaining() as u64) << 8;
            let done = self.board.shuffle(seed);
            if done {
                self.selected = None;
                self.hint = None;
                self.cue(Cue::Shuffle);
            }
            done
        }

        /// A click on tile `index`: select it, pair it with the selection, or
        /// refuse it (covered or boxed in).
        fn click_tile(&mut self, index: usize) {
            self.hint = None;
            if self.selected == Some(index) {
                self.selected = None;
                return;
            }
            if !self.board.is_free(index) {
                self.cue(Cue::Refused);
                return;
            }
            let Some(first) = self.selected else {
                self.selected = Some(index);
                self.cue(Cue::Select);
                return;
            };
            let (ta, tb) = (self.board.tiles()[first].unwrap(), self.board.tiles()[index].unwrap());
            if self.board.remove_pair(first, index).is_ok() {
                self.undo.push((first, ta, index, tb));
                self.selected = None;
                self.started = true;
                if self.board.is_cleared() {
                    if !self.recorded {
                        self.stats.record_win(self.seconds);
                        self.recorded = true;
                        self.events.push(Event::SettingsChanged);
                    }
                    self.overlay = Some(Overlay::Won);
                    self.cue(Cue::Win);
                } else {
                    self.cue(Cue::Remove);
                }
            } else {
                // Not its pair: the new tile becomes the selection.
                self.selected = Some(index);
                self.cue(Cue::Select);
            }
        }

        /// The topmost tile at a point.
        fn tile_at(&self, x: i32, y: i32) -> Option<usize> {
            let mut order: Vec<usize> =
                (0..self.board.tiles().len()).filter(|&i| self.board.tiles()[i].is_some()).collect();
            order.sort_by_key(|&i| {
                let p = self.board.tiles()[i].unwrap().pos;
                (-p.z, -p.y, -p.x)
            });
            order.into_iter().find(|&i| tile_rect(self.board.tiles()[i].unwrap()).contains(x, y))
        }

        pub fn menu(&self, index: usize) -> Menu {
            let entries = entries(index)
                .iter()
                .map(|entry| match entry {
                    Some(cmd) => MenuEntry {
                        disabled: match cmd {
                            Command::Undo => self.undo.is_empty(),
                            Command::Hint | Command::Shuffle => self.board.is_cleared(),
                            _ => false,
                        },
                        mark: (*cmd == Command::Sound && self.sound).then_some(Mark::Check),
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
        pub fn command(&mut self, command: Command) -> bool {
            match command {
                Command::Undo => {
                    self.undo();
                }
                Command::Hint => {
                    if !self.hint() {
                        self.cue(Cue::Refused);
                    }
                }
                Command::Shuffle => {
                    if !self.shuffle() {
                        self.cue(Cue::Refused);
                    }
                }
                Command::Statistics => self.overlay = Some(Overlay::Statistics),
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

        fn status_message(&self) -> String {
            if self.board.is_cleared() {
                return "Board cleared!".to_string();
            }
            if self.board.is_stuck() {
                return "No pairs left: Shuffle or Undo.".to_string();
            }
            if self.hint.is_some() {
                return "The hinted pair is outlined.".to_string();
            }
            if self.selected.is_some() {
                return "Now click its matching free tile.".to_string();
            }
            "Click two matching free tiles.".to_string()
        }

        fn overlay_lines(&self, overlay: Overlay) -> (String, Vec<String>) {
            match overlay {
                Overlay::Help => (
                    "How to play Mahjong Titans".to_string(),
                    vec![
                        "Remove pairs of matching tiles until the board is clear.".into(),
                        "A tile is free when nothing covers it and at least one".into(),
                        "long side (left or right) is open. Free tiles are brighter.".into(),
                        "Any flower matches any flower; any season any season.".into(),
                        "".into(),
                        "Every deal can be cleared. If no pair can move, Shuffle".into(),
                        "rearranges the tiles left and keeps the board clearable.".into(),
                        "H shows a hint, S shuffles, Ctrl+Z undoes, F2 new game.".into(),
                    ],
                ),
                Overlay::About => (
                    "About Mahjong Titans".to_string(),
                    vec![
                        "Mahjong Titans for Bevel Frutivia.".into(),
                        "Recreated natively with our own tile art and sounds;".into(),
                        "every deal is solvable by construction.".into(),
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
                Overlay::Won => (
                    "Board cleared!".to_string(),
                    vec![
                        format!("Cleared in {} seconds.", self.seconds),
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

        fn paint_tile(&self, fb: &mut Framebuffer, fonts: &Fonts, index: usize, tile: Tile, free: bool) {
            let r = tile_rect(tile);
            // The tile's side, showing at the right and bottom.
            fb.fill(Rect::new(r.x + 3, r.y + 3, r.w, r.h), rgb(0x8a7a5a));
            let paper = if free { rgb(0xfff6dd) } else { rgb(0xe6dcbc) };
            fb.fill(r, paper);
            let selected = self.selected == Some(index);
            let hinted = self.hint.is_some_and(|(a, b)| a == index || b == index);
            let edge = if selected {
                rgb(0x2050c0)
            } else if hinted {
                rgb(0xc02020)
            } else {
                rgb(0x555555)
            };
            fb.frame(r, edge, edge);
            if selected || hinted {
                fb.frame(r.inset(1, 1, 1, 1), edge, edge);
            }
            paint_face(fb, fonts, r, tile.kind, paper);
        }

        fn paint_board(&self, fb: &mut Framebuffer, fonts: &Fonts) {
            fb.fill(BOARD, TABLE);
            let free = self.board.free_tiles();
            // Bottom layer first, then up; within a layer, top rows first so
            // lower tiles overlap the sides above them as tiles do.
            let mut order: Vec<usize> =
                (0..self.board.tiles().len()).filter(|&i| self.board.tiles()[i].is_some()).collect();
            order.sort_by_key(|&i| {
                let p = self.board.tiles()[i].unwrap().pos;
                (p.z, p.y, p.x)
            });
            for i in order {
                let tile = self.board.tiles()[i].unwrap();
                self.paint_tile(fb, fonts, i, tile, free.contains(&i));
            }
        }
    }

    /// The spots of a dots/bamboo rank, as (column, row) in a 3×3 grid.
    fn spots(rank: u8) -> &'static [(i32, i32)] {
        match rank {
            1 => &[(1, 1)],
            2 => &[(1, 0), (1, 2)],
            3 => &[(0, 0), (1, 1), (2, 2)],
            4 => &[(0, 0), (2, 0), (0, 2), (2, 2)],
            5 => &[(0, 0), (2, 0), (1, 1), (0, 2), (2, 2)],
            6 => &[(0, 0), (2, 0), (0, 1), (2, 1), (0, 2), (2, 2)],
            7 => &[(0, 0), (1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (2, 2)],
            8 => &[(0, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2), (2, 2), (1, 1)],
            _ => &[(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1), (0, 2), (1, 2), (2, 2)],
        }
    }

    /// A tile's face, our own drawing: shapes and letters on the ivory.
    fn paint_face(fb: &mut Framebuffer, fonts: &Fonts, r: Rect, kind: TileKind, paper: u32) {
        let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
        let blue = rgb(0x1a3a8a);
        let red = rgb(0xc02020);
        let green = rgb(0x1a7a3a);
        let corner = |fb: &mut Framebuffer, text: &str, color: u32| {
            fonts.regular.draw(fb, r.x + 3, r.y + 2, text, color);
        };
        match kind {
            TileKind::Dots(n) => {
                corner(fb, &n.to_string(), blue);
                if n == 1 {
                    ring(fb, cx, cy + 2, 13, green, paper);
                    ring(fb, cx, cy + 2, 8, red, paper);
                    disc(fb, cx, cy + 2, 3, blue);
                } else {
                    for (i, &(gx, gy)) in spots(n).iter().enumerate() {
                        let color = [blue, green, red][i % 3];
                        ring(fb, r.x + 10 + gx * 11, r.y + 14 + gy * 13, 5, color, paper);
                    }
                }
            }
            TileKind::Bamboo(n) => {
                corner(fb, &n.to_string(), green);
                if n == 1 {
                    bamboo_stick(fb, cx, r.y + 14, 30, green);
                    disc(fb, cx - 7, r.y + 16, 4, green);
                    disc(fb, cx + 7, r.y + 16, 4, green);
                    disc(fb, cx, r.y + 10, 3, red);
                } else {
                    for &(gx, gy) in spots(n) {
                        bamboo_stick(fb, r.x + 10 + gx * 11, r.y + 9 + gy * 13, 11, green);
                    }
                }
            }
            TileKind::Characters(n) => {
                // Our own character-like strokes above, the rank below.
                let top = r.y + 8;
                fb.hline(cx - 9, top, 19, blue);
                fb.vline(cx, top, 12, blue);
                fb.hline(cx - 7, top + 6, 15, blue);
                fb.vline(cx - 7, top + 6, 8, blue);
                fb.vline(cx + 7, top + 6, 8, blue);
                fb.hline(cx - 7, top + 13, 15, blue);
                let text = n.to_string();
                let x = cx - fonts.bold.measure(&text) / 2;
                fonts.bold.draw(fb, x, r.y + 30, &text, red);
                corner(fb, &text, red);
            }
            TileKind::Wind(n) => {
                let letter = ["E", "S", "W", "N"][usize::from(n.min(3))];
                let x = cx - fonts.bold.measure(letter) / 2;
                fonts.bold.draw(fb, x, cy - 16, letter, blue);
                // A small compass rose under the letter.
                disc(fb, cx, cy + 12, 2, red);
                fb.vline(cx, cy + 4, 16, blue);
                fb.hline(cx - 8, cy + 12, 17, blue);
                corner(fb, "W", blue);
            }
            TileKind::Dragon(n) => {
                let color = [red, green, blue][usize::from(n.min(2))];
                ring(fb, cx, cy - 2, 12, color, paper);
                ring(fb, cx, cy - 2, 7, color, paper);
                disc(fb, cx, cy - 2, 3, color);
                corner(fb, "D", color);
            }
            TileKind::Flower(n) => {
                for k in 0..5 {
                    let (dx, dy) = [(0, -9), (8, -3), (5, 7), (-5, 7), (-8, -3)][k];
                    disc(fb, cx + dx, cy - 2 + dy, 6, rgb(0xe88ab0));
                }
                disc(fb, cx, cy - 2, 4, rgb(0xf0c020));
                bamboo_stick(fb, cx, cy + 8, 12, green);
                corner(fb, &format!("F{}", n + 1), red);
            }
            TileKind::Season(n) => {
                disc(fb, cx + 8, r.y + 12, 5, rgb(0xf0c020));
                // A leaf: two arcs of green.
                for dy in -10i32..=10 {
                    let w = (10 - dy.abs()) * 3 / 4;
                    fb.hline(cx - 4 - w / 2, cy + dy, w + 1, green);
                }
                fb.vline(cx - 4, cy - 10, 24, rgb(0x0d4d24));
                corner(fb, &format!("S{}", n + 1), green);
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

    impl Form for MahjongWindow {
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
            self.paint_board(fb, fonts);
            let c = &theme.colors;
            let status = Rect::new(BOARD.x, BOARD.bottom(), BOARD.w, STATUS_H);
            fb.fill(status, c.face);
            fb.hline(status.x, status.y, status.w, c.shadow);
            fonts.regular.draw(fb, status.x + 4, status.y + 3, &self.status_message(), c.text);
            let counters = format!(
                "Tiles: {}   Pairs: {}   Time: {}",
                self.board.remaining(),
                self.board.available_moves().len(),
                self.seconds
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
            if !mods.ctrl {
                match key {
                    Key::Other(vk) if vk == u16::from(b'H') => {
                        self.command(Command::Hint);
                        return Some(Vec::new());
                    }
                    Key::Other(vk) if vk == u16::from(b'S') => {
                        self.command(Command::Shuffle);
                        return Some(Vec::new());
                    }
                    _ => {}
                }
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
            if self.overlay.take().is_some() {
                return Press::Done;
            }
            match part {
                Some(Part::Board) => {
                    if let Some(index) = self.tile_at(x, y) {
                        self.click_tile(index);
                    } else {
                        self.selected = None;
                        self.hint = None;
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
            None
        }

        fn button(&mut self, button: Button, down: bool, x: i32, y: i32) -> Vec<Effect<Part>> {
            if button == Button::Right
                && !down
                && kit::TITLE_ROWS.contains(&y)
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

        fn fonts() -> (Font, Font) {
            (
                Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap(),
                Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap(),
            )
        }

        fn click(form: &mut MahjongWindow, index: usize) {
            let r = tile_rect(form.board.tiles()[index].unwrap());
            let mut input = Controller::default();
            input.mouse_down(form, r.x + r.w / 2, r.y + r.h / 2);
            input.mouse_up(form, r.x + r.w / 2, r.y + r.h / 2);
        }

        #[test]
        fn clicking_a_hinted_pair_removes_it_and_undo_puts_it_back() {
            let mut form = MahjongWindow::new(Era::Win2000, 42, Statistics::default(), true);
            assert!(form.command(Command::Hint));
            let (a, b) = form.hint.unwrap();
            click(&mut form, a);
            assert_eq!(form.selected, Some(a));
            click(&mut form, b);
            assert_eq!(form.board.remaining(), 142);
            assert!(form.started);
            assert!(form.command(Command::Undo));
            assert_eq!(form.board.remaining(), 144);
            // A covered tile refuses selection.
            let buried = (0..form.board.tiles().len())
                .find(|&i| form.board.tiles()[i].is_some_and(|tile| tile.pos.z == 0) && !form.board.is_free(i))
                .unwrap();
            form.click_tile(buried);
            assert_eq!(form.selected, None);
        }

        #[test]
        fn shuffle_and_new_game_and_statistics() {
            let mut form = MahjongWindow::new(Era::Win2000, 7, Statistics::default(), false);
            let (a, b) = form.board.available_moves()[0];
            form.click_tile(a);
            form.click_tile(b);
            assert_eq!(form.board.remaining(), 142);
            assert!(form.command(Command::Shuffle));
            assert_eq!(form.board.remaining(), 142);
            assert!(!form.board.available_moves().is_empty());
            form.new_game(8);
            assert_eq!(form.stats.played, 1, "the abandoned game counts as a loss");
            assert_eq!(form.board.remaining(), 144);
            let text = form.settings_merged_into("note = keep\r\nplayed = 9\r\n");
            assert!(text.contains("note = keep\r\n") && text.contains("played = 1\r\n"), "{text}");
            let mut other = MahjongWindow::new(Era::Win2000, 1, Statistics::default(), true);
            other.apply_settings(&text);
            assert_eq!(other.stats, form.stats);
            assert!(!other.sound);
        }

        #[test]
        fn the_window_paints_and_the_menus_line_up() {
            let (regular, bold) = fonts();
            let fonts = Fonts { regular: &regular, bold: &bold };
            let mut form = MahjongWindow::new(Era::Win2000, 5, Statistics::default(), true);
            form.layout(&fonts);
            let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0);
            form.paint(&mut fb, theme::theme(Era::Win2000), &fonts);
            assert_eq!(fb.get(BOARD.x + 2, BOARD.y + 2), TABLE);
            assert_eq!(form.menu(0).entries.len(), GAME_MENU.len());
            assert_eq!(command_at(0, 0), Some(Command::NewGame));
            assert_eq!(command_at(1, 2), Some(Command::About));
            for size in [16, 32] {
                let icon = program_icon(size);
                assert_eq!((icon.width, icon.height), (size, size));
                assert!(icon.pixels.iter().any(|&p| p >> 24 != 0));
            }
            for cue in [Cue::Select, Cue::Remove, Cue::Refused, Cue::Shuffle, Cue::Win] {
                assert_eq!(&cue.wave()[..4], b"RIFF");
            }
        }
    }
}
