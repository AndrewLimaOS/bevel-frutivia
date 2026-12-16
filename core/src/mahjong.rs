//! Mahjong Titans, first native logic: the tile set, the free-tile rule and
//! a deal that is solvable by construction. No window, no art yet — this is
//! the testable core the future `crate::mahjong` window will sit on (see the
//! recreation plan in `crate::win7games`).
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
//! This file depends on nothing else in the crate, so it can be tested on
//! its own (`rustc --test core/src/mahjong.rs`). The coordinator registers
//! `pub mod mahjong;` in `lib.rs`.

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
    fn fresh_deal_always_has_a_move() {
        for seed in 0..50 {
            let board = Board::deal(seed);
            assert!(!board.available_moves().is_empty(), "seed {seed}");
            assert!(!board.is_stuck(), "seed {seed}");
        }
    }
}
