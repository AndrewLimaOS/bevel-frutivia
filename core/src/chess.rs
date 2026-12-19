//! Chess Titans: chess against a local engine, as pure logic. The rules
//! (legal move generation whole: castling with its check rules, en passant,
//! promotion), check, checkmate, stalemate, the threefold-repetition,
//! fifty-move and insufficient-material draws, SAN move history, undo and
//! FEN in and out live here; the window that paints the board is [`window`]
//! at the end of this file, and the rules above it know nothing about eras
//! or pixels.
//!
//! The engine is a negamax alpha-beta search over copy-made positions with
//! a material + piece-square-table evaluation and capture-first move
//! ordering (MVV-LVA). Three difficulties: Easy searches one ply and plays
//! with seeded randomness (occasional blunders, so a beginner can win),
//! Medium two plies, Hard four. The search is synchronous and bounded by
//! depth alone: Hard from the opening visits on the order of tens of
//! thousands of positions, which is a blink in a release build and well
//! under a second in a debug one; the window asks the host for a timer
//! tick before searching, so the player's own move paints first and no
//! thread is needed. Repetition is not scored inside the search (the game
//! itself still declares the threefold draw), and there is no quiescence
//! search: at these depths the horizon effect is part of the charm, and
//! the mate and hanging-piece tests pin the tactics it must not miss.
//!
//! Squares are numbered `rank * 8 + file` with a1 = 0 and h8 = 63, so
//! White's pawns walk towards larger numbers. A [`Position`] is `Copy`:
//! making a move returns the next position and leaves the old one whole,
//! which is what the search and the undo stack both lean on.

/// One side of the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    White,
    Black,
}

impl Color {
    pub const ALL: [Self; 2] = [Self::White, Self::Black];

    pub fn opposite(self) -> Self {
        match self {
            Self::White => Self::Black,
            Self::Black => Self::White,
        }
    }

    /// "White" or "Black", as the status line says it.
    pub fn name(self) -> &'static str {
        match self {
            Self::White => "White",
            Self::Black => "Black",
        }
    }
}

/// The kind of a piece, pawn to king.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PieceKind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl PieceKind {
    pub const ALL: [Self; 6] =
        [Self::Pawn, Self::Knight, Self::Bishop, Self::Rook, Self::Queen, Self::King];

    /// The SAN letter (empty for a pawn, as notation writes it).
    pub fn letter(self) -> &'static str {
        match self {
            Self::Pawn => "",
            Self::Knight => "N",
            Self::Bishop => "B",
            Self::Rook => "R",
            Self::Queen => "Q",
            Self::King => "K",
        }
    }

    /// The FEN letter, upper case; Black's are the lower-case form.
    pub fn fen_letter(self) -> char {
        match self {
            Self::Pawn => 'P',
            Self::Knight => 'N',
            Self::Bishop => 'B',
            Self::Rook => 'R',
            Self::Queen => 'Q',
            Self::King => 'K',
        }
    }

    /// Material value in centipawns, the engine's yardstick (the king's is
    /// notional: it is never captured, and mate is scored apart).
    pub fn value(self) -> i32 {
        match self {
            Self::Pawn => 100,
            Self::Knight => 320,
            Self::Bishop => 330,
            Self::Rook => 500,
            Self::Queen => 900,
            Self::King => 20_000,
        }
    }
}

/// One piece on one square.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Piece {
    pub color: Color,
    pub kind: PieceKind,
}

impl Piece {
    pub fn new(color: Color, kind: PieceKind) -> Self {
        Self { color, kind }
    }
}

/// A square, 0 (a1) to 63 (h8): `rank * 8 + file`, rank 0 is White's home
/// rank, file 0 is the a-file.
pub type Square = u8;

/// The square at (`file`, `rank`), each 0..8, when it is on the board.
pub fn square(file: i32, rank: i32) -> Option<Square> {
    if (0..8).contains(&file) && (0..8).contains(&rank) {
        Some((rank * 8 + file) as Square)
    } else {
        None
    }
}

pub fn file_of(sq: Square) -> i32 {
    i32::from(sq % 8)
}

pub fn rank_of(sq: Square) -> i32 {
    i32::from(sq / 8)
}

/// "e4" and friends.
pub fn square_name(sq: Square) -> String {
    let file = (b'a' + sq % 8) as char;
    let rank = (b'1' + sq / 8) as char;
    let mut name = String::with_capacity(2);
    name.push(file);
    name.push(rank);
    name
}

/// Parses "e4"; anything else is `None`.
pub fn parse_square(text: &str) -> Option<Square> {
    let bytes = text.as_bytes();
    if bytes.len() != 2 {
        return None;
    }
    let file = i32::from(bytes[0].wrapping_sub(b'a'));
    let rank = i32::from(bytes[1].wrapping_sub(b'1'));
    square(file, rank)
}

/// One move: from, to, and what a pawn promotes to (only ever set on a
/// pawn move to the last rank; the four promotions are four moves).
/// Captures, castling and en passant are read off the position the move
/// is made in, so a move alone never lies about what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Move {
    pub from: Square,
    pub to: Square,
    pub promotion: Option<PieceKind>,
}

impl Move {
    pub fn new(from: Square, to: Square) -> Self {
        Self { from, to, promotion: None }
    }

    pub fn promoting(from: Square, to: Square, kind: PieceKind) -> Self {
        Self { from, to, promotion: Some(kind) }
    }

    /// "e2e4", "e7e8q": the coordinate form, handy in tests and logs.
    pub fn coordinate(self) -> String {
        let mut text = square_name(self.from);
        text.push_str(&square_name(self.to));
        if let Some(kind) = self.promotion {
            text.push(kind.fen_letter().to_ascii_lowercase());
        }
        text
    }
}

/// Castling rights, one bit per corner still allowed to castle.
pub const CASTLE_WHITE_KING: u8 = 1;
pub const CASTLE_WHITE_QUEEN: u8 = 2;
pub const CASTLE_BLACK_KING: u8 = 4;
pub const CASTLE_BLACK_QUEEN: u8 = 8;

/// The board at one moment, whole and `Copy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub board: [Option<Piece>; 64],
    pub turn: Color,
    /// The `CASTLE_*` bits still standing.
    pub castling: u8,
    /// The square behind a pawn that just walked two, if any.
    pub en_passant: Option<Square>,
    /// Plies since the last pawn move or capture (the fifty-move rule).
    pub halfmove_clock: u32,
    /// The move number, counting White's moves from 1.
    pub fullmove_number: u32,
}

impl Default for Position {
    fn default() -> Self {
        Self::starting()
    }
}

impl Position {
    /// The starting position.
    pub fn starting() -> Self {
        let back = [
            PieceKind::Rook,
            PieceKind::Knight,
            PieceKind::Bishop,
            PieceKind::Queen,
            PieceKind::King,
            PieceKind::Bishop,
            PieceKind::Knight,
            PieceKind::Rook,
        ];
        let mut board = [None; 64];
        for (file, kind) in back.into_iter().enumerate() {
            board[file] = Some(Piece::new(Color::White, kind));
            board[8 + file] = Some(Piece::new(Color::White, PieceKind::Pawn));
            board[48 + file] = Some(Piece::new(Color::Black, PieceKind::Pawn));
            board[56 + file] = Some(Piece::new(Color::Black, kind));
        }
        Self {
            board,
            turn: Color::White,
            castling: CASTLE_WHITE_KING | CASTLE_WHITE_QUEEN | CASTLE_BLACK_KING | CASTLE_BLACK_QUEEN,
            en_passant: None,
            halfmove_clock: 0,
            fullmove_number: 1,
        }
    }

    /// An empty board with White to move, for building test positions.
    pub fn empty() -> Self {
        Self {
            board: [None; 64],
            turn: Color::White,
            castling: 0,
            en_passant: None,
            halfmove_clock: 0,
            fullmove_number: 1,
        }
    }

    pub fn piece_at(&self, sq: Square) -> Option<Piece> {
        self.board.get(usize::from(sq)).copied().flatten()
    }

    pub fn king_square(&self, color: Color) -> Option<Square> {
        self.board.iter().position(|p| *p == Some(Piece::new(color, PieceKind::King))).map(|i| i as Square)
    }

    /// Whether `by` attacks `sq` (a pinned piece still counts as attacking,
    /// as the laws have it for where a king may walk).
    pub fn is_attacked(&self, sq: Square, by: Color) -> bool {
        let (file, rank) = (file_of(sq), rank_of(sq));
        // Pawns: a white pawn attacks from one rank below, black from above.
        let pawn_rank = if by == Color::White { rank - 1 } else { rank + 1 };
        for df in [-1, 1] {
            if let Some(from) = square(file + df, pawn_rank)
                && self.piece_at(from) == Some(Piece::new(by, PieceKind::Pawn))
            {
                return true;
            }
        }
        for (df, dr) in [(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)] {
            if let Some(from) = square(file + df, rank + dr)
                && self.piece_at(from) == Some(Piece::new(by, PieceKind::Knight))
            {
                return true;
            }
        }
        for df in -1..=1 {
            for dr in -1..=1 {
                if (df, dr) != (0, 0)
                    && let Some(from) = square(file + df, rank + dr)
                    && self.piece_at(from) == Some(Piece::new(by, PieceKind::King))
                {
                    return true;
                }
            }
        }
        // Sliders: rook and queen along the lines, bishop and queen on the diagonals.
        let rays: [((i32, i32), PieceKind); 8] = [
            ((1, 0), PieceKind::Rook),
            ((-1, 0), PieceKind::Rook),
            ((0, 1), PieceKind::Rook),
            ((0, -1), PieceKind::Rook),
            ((1, 1), PieceKind::Bishop),
            ((1, -1), PieceKind::Bishop),
            ((-1, 1), PieceKind::Bishop),
            ((-1, -1), PieceKind::Bishop),
        ];
        for ((df, dr), slider) in rays {
            let (mut f, mut r) = (file + df, rank + dr);
            while let Some(at) = square(f, r) {
                match self.piece_at(at) {
                    None => {
                        f += df;
                        r += dr;
                    }
                    Some(piece) => {
                        if piece.color == by && (piece.kind == slider || piece.kind == PieceKind::Queen) {
                            return true;
                        }
                        break;
                    }
                }
            }
        }
        false
    }

    /// Whether `color`'s king is in check (no king: not in check, so a
    /// built position without one degrades instead of panicking).
    pub fn in_check(&self, color: Color) -> bool {
        self.king_square(color).is_some_and(|king| self.is_attacked(king, color.opposite()))
    }

    /// Every move the side to move may make by the movement rules. Castling
    /// already honours its check rules here (not out of, through or into
    /// check); every other move is filtered for king safety by
    /// [`Position::legal_moves`].
    pub fn pseudo_legal_moves(&self) -> Vec<Move> {
        let mut moves = Vec::with_capacity(48);
        for from in 0..64u8 {
            let Some(piece) = self.piece_at(from) else { continue };
            if piece.color != self.turn {
                continue;
            }
            self.piece_moves(from, piece, &mut moves);
        }
        moves
    }

    fn piece_moves(&self, from: Square, piece: Piece, moves: &mut Vec<Move>) {
        let (file, rank) = (file_of(from), rank_of(from));
        // A step to (f, r): true while a slider may walk on.
        let step = |moves: &mut Vec<Move>, f: i32, r: i32| -> bool {
            let Some(to) = square(f, r) else { return false };
            match self.piece_at(to) {
                None => {
                    moves.push(Move::new(from, to));
                    true
                }
                Some(other) => {
                    if other.color != piece.color {
                        moves.push(Move::new(from, to));
                    }
                    false
                }
            }
        };
        match piece.kind {
            PieceKind::Pawn => {
                let dir = if piece.color == Color::White { 1 } else { -1 };
                let start_rank = if piece.color == Color::White { 1 } else { 6 };
                let last_rank = if piece.color == Color::White { 7 } else { 0 };
                let push = |moves: &mut Vec<Move>, to: Square| {
                    if rank_of(to) == last_rank {
                        for kind in [PieceKind::Queen, PieceKind::Rook, PieceKind::Bishop, PieceKind::Knight] {
                            moves.push(Move::promoting(from, to, kind));
                        }
                    } else {
                        moves.push(Move::new(from, to));
                    }
                };
                if let Some(one) = square(file, rank + dir)
                    && self.piece_at(one).is_none()
                {
                    push(moves, one);
                    if rank == start_rank
                        && let Some(two) = square(file, rank + 2 * dir)
                        && self.piece_at(two).is_none()
                    {
                        moves.push(Move::new(from, two));
                    }
                }
                for df in [-1, 1] {
                    let Some(to) = square(file + df, rank + dir) else { continue };
                    match self.piece_at(to) {
                        Some(other) if other.color != piece.color => push(moves, to),
                        // En passant, with the pawn that walked two beside us.
                        None if self.en_passant == Some(to)
                            && square(file + df, rank).is_some_and(|beside| {
                                self.piece_at(beside) == Some(Piece::new(piece.color.opposite(), PieceKind::Pawn))
                            }) =>
                        {
                            moves.push(Move::new(from, to))
                        }
                        _ => {}
                    }
                }
            }
            PieceKind::Knight => {
                for (df, dr) in [(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)] {
                    step(moves, file + df, rank + dr);
                }
            }
            PieceKind::King => {
                for df in -1..=1 {
                    for dr in -1..=1 {
                        if (df, dr) != (0, 0) {
                            step(moves, file + df, rank + dr);
                        }
                    }
                }
                self.castling_moves(from, piece.color, moves);
            }
            PieceKind::Bishop | PieceKind::Rook | PieceKind::Queen => {
                let dirs: &[(i32, i32)] = match piece.kind {
                    PieceKind::Bishop => &[(1, 1), (1, -1), (-1, 1), (-1, -1)],
                    PieceKind::Rook => &[(1, 0), (-1, 0), (0, 1), (0, -1)],
                    _ => &[(1, 1), (1, -1), (-1, 1), (-1, -1), (1, 0), (-1, 0), (0, 1), (0, -1)],
                };
                for &(df, dr) in dirs {
                    let (mut f, mut r) = (file + df, rank + dr);
                    while step(moves, f, r) {
                        f += df;
                        r += dr;
                    }
                }
            }
        }
    }

    fn castling_moves(&self, from: Square, color: Color, moves: &mut Vec<Move>) {
        let home = if color == Color::White { 0 } else { 7 };
        if from != square(4, home).expect("e-file home square is on the board") {
            return;
        }
        let enemy = color.opposite();
        let (king_side, queen_side) = if color == Color::White {
            (CASTLE_WHITE_KING, CASTLE_WHITE_QUEEN)
        } else {
            (CASTLE_BLACK_KING, CASTLE_BLACK_QUEEN)
        };
        let rook = Some(Piece::new(color, PieceKind::Rook));
        let empty = |f: i32| square(f, home).is_some_and(|sq| self.piece_at(sq).is_none());
        let safe = |f: i32| square(f, home).is_some_and(|sq| !self.is_attacked(sq, enemy));
        if self.castling & king_side != 0
            && square(7, home).is_some_and(|sq| self.piece_at(sq) == rook)
            && empty(5)
            && empty(6)
            && safe(4)
            && safe(5)
            && safe(6)
        {
            moves.push(Move::new(from, square(6, home).expect("g-file home square")));
        }
        if self.castling & queen_side != 0
            && square(0, home).is_some_and(|sq| self.piece_at(sq) == rook)
            && empty(1)
            && empty(2)
            && empty(3)
            && safe(4)
            && safe(3)
            && safe(2)
        {
            moves.push(Move::new(from, square(2, home).expect("c-file home square")));
        }
    }

    /// The moves the side to move may really play: pseudo-legal, and the
    /// own king not left in check (which also refuses the en-passant
    /// capture that uncovers a line, as it should).
    pub fn legal_moves(&self) -> Vec<Move> {
        self.pseudo_legal_moves()
            .into_iter()
            .filter(|mv| !self.make_move(*mv).in_check(self.turn))
            .collect()
    }

    pub fn legal_moves_from(&self, from: Square) -> Vec<Move> {
        self.legal_moves().into_iter().filter(|mv| mv.from == from).collect()
    }

    pub fn is_legal(&self, mv: Move) -> bool {
        self.legal_moves().contains(&mv)
    }

    /// Whether `mv` captures in this position (en passant included).
    pub fn is_capture(&self, mv: Move) -> bool {
        self.piece_at(mv.to).is_some()
            || (self.en_passant == Some(mv.to)
                && self.piece_at(mv.from).is_some_and(|p| p.kind == PieceKind::Pawn))
    }

    /// Whether `mv` is castling in this position.
    pub fn is_castling(&self, mv: Move) -> bool {
        self.piece_at(mv.from).is_some_and(|p| p.kind == PieceKind::King)
            && (file_of(mv.to) - file_of(mv.from)).abs() == 2
    }

    /// The position after `mv`, which the caller has checked is legal
    /// (the search and [`Game::apply`] both do). Making an illegal move
    /// still produces a position, just not one the laws would reach.
    pub fn make_move(&self, mv: Move) -> Position {
        let mut next = *self;
        let Some(piece) = self.piece_at(mv.from) else { return next };
        let captured = self.piece_at(mv.to);
        let en_passant_capture = piece.kind == PieceKind::Pawn
            && self.en_passant == Some(mv.to)
            && captured.is_none()
            && file_of(mv.from) != file_of(mv.to);
        next.board[usize::from(mv.from)] = None;
        if en_passant_capture {
            let taken = square(file_of(mv.to), rank_of(mv.from)).expect("the taken pawn's square");
            next.board[usize::from(taken)] = None;
        }
        let placed = match mv.promotion {
            Some(kind) if piece.kind == PieceKind::Pawn => Piece::new(piece.color, kind),
            _ => piece,
        };
        next.board[usize::from(mv.to)] = Some(placed);
        if self.is_castling(mv) {
            let home = rank_of(mv.from);
            let (rook_from, rook_to) = if file_of(mv.to) == 6 { (7, 5) } else { (0, 3) };
            let from_sq = square(rook_from, home).expect("rook corner");
            let to_sq = square(rook_to, home).expect("rook landing square");
            next.board[usize::from(to_sq)] = next.board[usize::from(from_sq)];
            next.board[usize::from(from_sq)] = None;
        }
        // Castling rights fall when a king or rook moves, or a rook is taken
        // on its corner.
        let mut rights = self.castling;
        if piece.kind == PieceKind::King {
            rights &= if piece.color == Color::White {
                !(CASTLE_WHITE_KING | CASTLE_WHITE_QUEEN)
            } else {
                !(CASTLE_BLACK_KING | CASTLE_BLACK_QUEEN)
            };
        }
        for (corner, bit) in [(7u8, CASTLE_WHITE_KING), (0, CASTLE_WHITE_QUEEN), (63, CASTLE_BLACK_KING), (56, CASTLE_BLACK_QUEEN)] {
            if mv.from == corner || mv.to == corner {
                rights &= !bit;
            }
        }
        next.castling = rights;
        next.en_passant = if piece.kind == PieceKind::Pawn && (rank_of(mv.to) - rank_of(mv.from)).abs() == 2 {
            square(file_of(mv.from), (rank_of(mv.from) + rank_of(mv.to)) / 2)
        } else {
            None
        };
        next.halfmove_clock =
            if piece.kind == PieceKind::Pawn || captured.is_some() || en_passant_capture { 0 } else { self.halfmove_clock + 1 };
        if self.turn == Color::Black {
            next.fullmove_number = self.fullmove_number + 1;
        }
        next.turn = self.turn.opposite();
        next
    }

    /// Neither side can possibly mate: bare kings, one minor piece on the
    /// whole board, or one bishop each on the same colour of square.
    pub fn insufficient_material(&self) -> bool {
        let mut minors: Vec<(PieceKind, Square)> = Vec::new();
        for (i, piece) in self.board.iter().enumerate() {
            match piece {
                None => {}
                Some(p) if p.kind == PieceKind::King => {}
                Some(p) if p.kind == PieceKind::Bishop || p.kind == PieceKind::Knight => {
                    minors.push((p.kind, i as Square));
                }
                Some(_) => return false,
            }
        }
        match minors.as_slice() {
            [] | [_] => true,
            [(PieceKind::Bishop, a), (PieceKind::Bishop, b)] => {
                (file_of(*a) + rank_of(*a)) % 2 == (file_of(*b) + rank_of(*b)) % 2
            }
            _ => false,
        }
    }

    /// What the position alone decides, repetition aside: mate, stalemate,
    /// the fifty-move and insufficient-material draws, or play on. The
    /// fifty-move draw is declared as soon as the clock reaches 100 plies
    /// (the laws let a player claim it; a friendly game just ends).
    pub fn outcome(&self) -> Outcome {
        if self.insufficient_material() {
            return Outcome::Draw(DrawReason::InsufficientMaterial);
        }
        if self.legal_moves().is_empty() {
            if self.in_check(self.turn) {
                return Outcome::Checkmate { winner: self.turn.opposite() };
            }
            return Outcome::Stalemate;
        }
        if self.halfmove_clock >= 100 {
            return Outcome::Draw(DrawReason::FiftyMove);
        }
        Outcome::Ongoing
    }

    /// The FEN of this position.
    pub fn to_fen(&self) -> String {
        let mut fen = String::new();
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                let sq = square(file, rank).expect("board square");
                match self.piece_at(sq) {
                    None => empty += 1,
                    Some(piece) => {
                        if empty > 0 {
                            fen.push_str(&empty.to_string());
                            empty = 0;
                        }
                        let letter = piece.kind.fen_letter();
                        fen.push(if piece.color == Color::White { letter } else { letter.to_ascii_lowercase() });
                    }
                }
            }
            if empty > 0 {
                fen.push_str(&empty.to_string());
            }
            if rank > 0 {
                fen.push('/');
            }
        }
        fen.push_str(if self.turn == Color::White { " w " } else { " b " });
        let mut rights = String::new();
        for (bit, letter) in
            [(CASTLE_WHITE_KING, 'K'), (CASTLE_WHITE_QUEEN, 'Q'), (CASTLE_BLACK_KING, 'k'), (CASTLE_BLACK_QUEEN, 'q')]
        {
            if self.castling & bit != 0 {
                rights.push(letter);
            }
        }
        fen.push_str(if rights.is_empty() { "-" } else { &rights });
        fen.push(' ');
        match self.en_passant {
            Some(sq) => fen.push_str(&square_name(sq)),
            None => fen.push('-'),
        }
        fen.push_str(&format!(" {} {}", self.halfmove_clock, self.fullmove_number));
        fen
    }

    /// A position from FEN. The board, turn, castling and en-passant fields
    /// must be there and sane (exactly one king a side); the two counters
    /// may be left off. Anything else is refused rather than repaired.
    pub fn from_fen(fen: &str) -> Option<Position> {
        let mut fields = fen.split_whitespace();
        let rows: Vec<&str> = fields.next()?.split('/').collect();
        if rows.len() != 8 {
            return None;
        }
        let mut position = Position::empty();
        let mut kings = [0u32; 2];
        for (i, row) in rows.iter().enumerate() {
            let rank = 7 - i as i32;
            let mut file = 0i32;
            for ch in row.chars() {
                if let Some(skip) = ch.to_digit(10) {
                    if skip == 0 || skip > 8 {
                        return None;
                    }
                    file += skip as i32;
                    continue;
                }
                let kind = match ch.to_ascii_uppercase() {
                    'P' => PieceKind::Pawn,
                    'N' => PieceKind::Knight,
                    'B' => PieceKind::Bishop,
                    'R' => PieceKind::Rook,
                    'Q' => PieceKind::Queen,
                    'K' => PieceKind::King,
                    _ => return None,
                };
                let color = if ch.is_ascii_uppercase() { Color::White } else { Color::Black };
                if kind == PieceKind::King {
                    kings[color as usize] += 1;
                }
                if kind == PieceKind::Pawn && (rank == 0 || rank == 7) {
                    return None;
                }
                let sq = square(file, rank)?;
                position.board[usize::from(sq)] = Some(Piece::new(color, kind));
                file += 1;
            }
            if file != 8 {
                return None;
            }
        }
        if kings != [1, 1] {
            return None;
        }
        position.turn = match fields.next()? {
            "w" => Color::White,
            "b" => Color::Black,
            _ => return None,
        };
        let rights = fields.next()?;
        if rights != "-" {
            for ch in rights.chars() {
                position.castling |= match ch {
                    'K' => CASTLE_WHITE_KING,
                    'Q' => CASTLE_WHITE_QUEEN,
                    'k' => CASTLE_BLACK_KING,
                    'q' => CASTLE_BLACK_QUEEN,
                    _ => return None,
                };
            }
        }
        match fields.next()? {
            "-" => {}
            text => position.en_passant = Some(parse_square(text)?),
        }
        if let Some(text) = fields.next() {
            position.halfmove_clock = text.parse().ok()?;
        }
        if let Some(text) = fields.next() {
            position.fullmove_number = text.parse().ok()?;
        }
        Some(position)
    }

    /// The repetition key: board, turn and castling, plus the en-passant
    /// square only when a pawn could actually take on it (as the laws
    /// count a position the same when the capture is not there to make).
    fn repetition_key(&self) -> ([Option<Piece>; 64], Color, u8, Option<Square>) {
        let en_passant = self.en_passant.filter(|sq| {
            let rank = rank_of(*sq) + if self.turn == Color::White { -1 } else { 1 };
            [-1, 1].into_iter().any(|df| {
                square(file_of(*sq) + df, rank)
                    .is_some_and(|from| self.piece_at(from) == Some(Piece::new(self.turn, PieceKind::Pawn)))
            })
        });
        (self.board, self.turn, self.castling, en_passant)
    }
}

/// Why a game was drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawReason {
    Stalemate,
    ThreefoldRepetition,
    FiftyMove,
    InsufficientMaterial,
}

impl DrawReason {
    pub fn describe(self) -> &'static str {
        match self {
            Self::Stalemate => "stalemate",
            Self::ThreefoldRepetition => "threefold repetition",
            Self::FiftyMove => "the fifty-move rule",
            Self::InsufficientMaterial => "insufficient material",
        }
    }
}

/// Where a game stands. Stalemate is its own case (a draw, but the one
/// players name), the other draws carry their reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ongoing,
    Checkmate { winner: Color },
    Stalemate,
    Draw(DrawReason),
}

impl Outcome {
    pub fn is_over(self) -> bool {
        self != Outcome::Ongoing
    }

    /// "Checkmate: White wins", "Draw by stalemate", and so on; empty
    /// while the game is still on.
    pub fn describe(self) -> String {
        match self {
            Outcome::Ongoing => String::new(),
            Outcome::Checkmate { winner } => format!("Checkmate: {} wins", winner.name()),
            Outcome::Stalemate => "Draw by stalemate".to_string(),
            Outcome::Draw(reason) => format!("Draw by {}", reason.describe()),
        }
    }
}

/// The SAN of `mv` played in `position` (which must make it legal):
/// "Nf3", "exd5", "O-O", "e8=Q+", with file/rank disambiguation between
/// two pieces of a kind that could reach the same square.
pub fn san(position: &Position, mv: Move) -> String {
    let Some(piece) = position.piece_at(mv.from) else { return mv.coordinate() };
    let mut text = String::new();
    if position.is_castling(mv) {
        text.push_str(if file_of(mv.to) == 6 { "O-O" } else { "O-O-O" });
    } else {
        if piece.kind == PieceKind::Pawn {
            if position.is_capture(mv) {
                text.push((b'a' + mv.from % 8) as char);
            }
        } else {
            text.push_str(piece.kind.letter());
            let rivals: Vec<Move> = position
                .legal_moves()
                .into_iter()
                .filter(|other| {
                    other.to == mv.to
                        && other.from != mv.from
                        && position.piece_at(other.from) == Some(piece)
                })
                .collect();
            if !rivals.is_empty() {
                let same_file = rivals.iter().any(|r| file_of(r.from) == file_of(mv.from));
                let same_rank = rivals.iter().any(|r| rank_of(r.from) == rank_of(mv.from));
                if !same_file {
                    text.push((b'a' + mv.from % 8) as char);
                } else if !same_rank {
                    text.push((b'1' + mv.from / 8) as char);
                } else {
                    text.push_str(&square_name(mv.from));
                }
            }
        }
        if position.is_capture(mv) {
            text.push('x');
        }
        text.push_str(&square_name(mv.to));
        if let Some(kind) = mv.promotion {
            text.push('=');
            text.push(kind.fen_letter());
        }
    }
    let next = position.make_move(mv);
    if next.in_check(next.turn) {
        text.push(if next.legal_moves().is_empty() { '#' } else { '+' });
    }
    text
}

/// How many leaf positions the legal move tree holds at `depth`: the
/// move generator's report card (20, 400, 8902 from the start).
pub fn perft(position: &Position, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let moves = position.legal_moves();
    if depth == 1 {
        return moves.len() as u64;
    }
    moves.iter().map(|mv| perft(&position.make_move(*mv), depth - 1)).sum()
}

/// One game of chess: the position, every earlier position (undo is a
/// stack of them), the SAN history and the repetition count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    position: Position,
    history: Vec<Position>,
    san_history: Vec<String>,
    /// Every position reached, the first included, as repetition keys.
    seen: Vec<([Option<Piece>; 64], Color, u8, Option<Square>)>,
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

impl Game {
    /// A new game from the starting position.
    pub fn new() -> Self {
        Self::from_position(Position::starting())
    }

    pub fn from_position(position: Position) -> Self {
        Self { seen: vec![position.repetition_key()], position, history: Vec::new(), san_history: Vec::new() }
    }

    pub fn from_fen(fen: &str) -> Option<Self> {
        Position::from_fen(fen).map(Self::from_position)
    }

    pub fn position(&self) -> &Position {
        &self.position
    }

    pub fn turn(&self) -> Color {
        self.position.turn
    }

    pub fn legal_moves(&self) -> Vec<Move> {
        self.position.legal_moves()
    }

    pub fn legal_moves_from(&self, from: Square) -> Vec<Move> {
        self.position.legal_moves_from(from)
    }

    /// The SAN of every move played, White's first.
    pub fn san_history(&self) -> &[String] {
        &self.san_history
    }

    /// Plies played so far.
    pub fn plies(&self) -> usize {
        self.san_history.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    /// Where the game stands, threefold repetition included (declared as
    /// soon as a position stands for the third time, as the fifty-move
    /// draw is: a friendly game ends rather than waits for a claim).
    pub fn outcome(&self) -> Outcome {
        let outcome = self.position.outcome();
        if outcome != Outcome::Ongoing {
            return outcome;
        }
        let key = self.position.repetition_key();
        if self.seen.iter().filter(|seen| **seen == key).count() >= 3 {
            return Outcome::Draw(DrawReason::ThreefoldRepetition);
        }
        Outcome::Ongoing
    }

    pub fn in_check(&self) -> bool {
        self.position.in_check(self.position.turn)
    }

    /// Plays `mv` if it is legal here and the game is still on; returns
    /// the SAN it was written down as.
    pub fn apply(&mut self, mv: Move) -> Option<String> {
        if self.outcome().is_over() || !self.position.is_legal(mv) {
            return None;
        }
        let written = san(&self.position, mv);
        self.history.push(self.position);
        self.position = self.position.make_move(mv);
        self.san_history.push(written.clone());
        self.seen.push(self.position.repetition_key());
        Some(written)
    }

    /// Takes back one ply. The window takes back a pair (the player's move
    /// and the engine's answer) by calling this twice; the rules here only
    /// know about one move at a time.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.history.pop() else { return false };
        self.position = previous;
        self.san_history.pop();
        self.seen.pop();
        true
    }

    /// The pieces `color` has captured, strongest first: what the starting
    /// set holds that the board no longer does. (A promoted piece standing
    /// where a pawn was makes the count read as the pawn captured, which
    /// is how the captured tray in the window wants it.)
    pub fn captured_by(&self, color: Color) -> Vec<PieceKind> {

        let mut standing = [0u32; 5];
        for piece in self.position.board.iter().flatten() {
            if piece.color != color.opposite() {
                continue;
            }
            match piece.kind {
                PieceKind::Queen => standing[0] += 1,
                PieceKind::Rook => standing[1] += 1,
                PieceKind::Bishop => standing[2] += 1,
                PieceKind::Knight => standing[3] += 1,
                PieceKind::Pawn => standing[4] += 1,
                PieceKind::King => {}
            }
        }
        let kinds = [PieceKind::Queen, PieceKind::Rook, PieceKind::Bishop, PieceKind::Knight, PieceKind::Pawn];
        let full = [1, 2, 2, 2, 8]; // queen, rooks, bishops, knights, pawns
        let mut captured = Vec::new();
        for (i, kind) in kinds.into_iter().enumerate() {
            for _ in standing[i]..full[i] {
                captured.push(kind);
            }
        }
        captured
    }

    /// Material balance in centipawns from White's side, kings aside:
    /// positive when White is ahead. The window shows it by the trays.
    pub fn material_balance(&self) -> i32 {
        self.position
            .board
            .iter()
            .flatten()
            .filter(|p| p.kind != PieceKind::King)
            .map(|p| if p.color == Color::White { p.kind.value() } else { -p.kind.value() })
            .sum()
    }
}

/// How hard the engine plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    /// One ply, with seeded blunders: it hangs pieces and misses mates,
    /// like a beginner across the table.
    Easy,
    /// Two plies, honestly.
    #[default]
    Medium,
    /// Four plies with capture-first ordering.
    Hard,
}

impl Difficulty {
    pub const ALL: [Self; 3] = [Self::Easy, Self::Medium, Self::Hard];

    pub fn name(self) -> &'static str {
        match self {
            Self::Easy => "Easy",
            Self::Medium => "Medium",
            Self::Hard => "Hard",
        }
    }

    pub fn depth(self) -> u32 {
        match self {
            Self::Easy => 1,
            Self::Medium => 2,
            Self::Hard => 4,
        }
    }

    /// The settings-file word.
    pub fn setting(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Medium => "medium",
            Self::Hard => "hard",
        }
    }

    pub fn from_setting(text: &str) -> Option<Self> {
        match text {
            "easy" => Some(Self::Easy),
            "medium" => Some(Self::Medium),
            "hard" => Some(Self::Hard),
            _ => None,
        }
    }
}

/// Chess Titans' difficulty: a level from 1 (easiest) to 10
/// (hardest), with Beginner/Intermediate/Advanced presets at 2/5/8
/// (measured 2026-12-19). The level maps to search depth, evaluation
/// noise and blunder rate by our own mapping: the REA study found no
/// depth/time/nodes per level in the original (only a 1-3 s
/// presentation delay), so this ladder is named ours, not measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Level(pub u8);

impl Default for Level {
    fn default() -> Self {
        Self::INTERMEDIATE
    }
}

impl Level {
    pub const BEGINNER: Self = Self(2);
    pub const INTERMEDIATE: Self = Self(5);
    pub const ADVANCED: Self = Self(8);
    pub const ALL: [Self; 10] = [
        Self(1), Self(2), Self(3), Self(4), Self(5), Self(6), Self(7), Self(8), Self(9), Self(10),
    ];

    pub fn new(level: u8) -> Self {
        Self(level.clamp(1, 10))
    }
    pub fn preset_name(self) -> Option<&'static str> {
        match self {
            Self::BEGINNER => Some("Beginner"),
            Self::INTERMEDIATE => Some("Intermediate"),
            Self::ADVANCED => Some("Advanced"),
            _ => None,
        }
    }
    pub fn label(self) -> String {
        match self.preset_name() {
            Some(name) => format!("{name} (level {})", self.0),
            None => format!("Level {}", self.0),
        }
    }
    pub fn depth(self) -> u32 {
        match self.0 {
            1 | 2 => 1,
            3..=5 => 2,
            6..=8 => 3,
            _ => 4,
        }
    }
    /// Evaluation noise in centipawns added to every move's score.
    pub fn noise(self) -> i32 {
        (10 - i32::from(self.0)) * 30
    }
    /// One in this many moves is a blunder at low levels; 0 = never.
    pub fn blunder_in(self) -> u64 {
        match self.0 {
            1 => 2,
            2 => 3,
            3 => 5,
            4 => 9,
            _ => 0,
        }
    }
}

impl Difficulty {
    /// The Titans level this classic difficulty stands for.
    pub fn level(self) -> Level {
        match self {
            Self::Easy => Level::BEGINNER,
            Self::Medium => Level::INTERMEDIATE,
            Self::Hard => Level::ADVANCED,
        }
    }
}

/// The piece sets Change Appearance offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PieceSet {
    #[default]
    Porcelain,
    FrostedGlass,
    Wood,
    BlackAndGold,
}

impl PieceSet {
    pub const ALL: [Self; 4] = [Self::Porcelain, Self::FrostedGlass, Self::Wood, Self::BlackAndGold];
    pub fn name(self) -> &'static str {
        match self {
            Self::Porcelain => "Porcelain",
            Self::FrostedGlass => "Frosted Glass",
            Self::Wood => "Wood",
            Self::BlackAndGold => "Black & Gold",
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Self::Porcelain => "porcelain",
            Self::FrostedGlass => "frosted-glass",
            Self::Wood => "wood",
            Self::BlackAndGold => "black-and-gold",
        }
    }
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|set| set.word() == word)
    }
    /// (white fill, black fill, detail) as drawn by code.
    pub fn colors(self) -> (u32, u32, u32) {
        match self {
            Self::Porcelain => (0xFFFA_F8F0, 0xFF23_201C, 0xFFF0_EBDC),
            Self::FrostedGlass => (0xFFE8_F2F4, 0xFF5A_7A84, 0xFFFFFFFF),
            Self::Wood => (0xFFE8_C898, 0xFF6B_4226, 0xFFF4_E0B8),
            Self::BlackAndGold => (0xFFF6_C453, 0xFF18_1818, 0xFFF6_C453),
        }
    }
}

/// The boards Change Appearance offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoardStyle {
    #[default]
    Porcelain,
    Marble,
    Wood,
}

impl BoardStyle {
    pub const ALL: [Self; 3] = [Self::Porcelain, Self::Marble, Self::Wood];
    pub fn name(self) -> &'static str {
        match self {
            Self::Porcelain => "Porcelain",
            Self::Marble => "Marble",
            Self::Wood => "Wood",
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Self::Porcelain => "porcelain",
            Self::Marble => "marble",
            Self::Wood => "wood",
        }
    }
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.word() == word)
    }
    /// (light square, dark square, rim) as drawn by code.
    pub fn colors(self) -> (u32, u32, u32) {
        match self {
            Self::Porcelain => (0xFFF4_F0E6, 0xFF9A_B4C4, 0xFF5A_6E7E),
            Self::Marble => (0xFFEE_EEF0, 0xFF6E_7A84, 0xFF3E_464E),
            Self::Wood => (0xFFF0_D9B5, 0xFFB5_8863, 0xFF7A_4A28),
        }
    }
}

/// A small deterministic generator (splitmix64), so Easy's blunders are
/// reproducible from a seed: the same seed and position, the same move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A roll in 0..bound (bound 0 rolls 0).
    pub fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 { 0 } else { self.next_u64() % bound }
    }
}

/// Mate is worth this, less the ply it lands on, so faster mates win.
const MATE: i32 = 100_000;

/// Piece-square tables from White's side, a1 first: the classic simplified
/// values every small engine starts from (written out rank by rank from
/// rank 1, so they read as the board does from White's chair).
const PAWN_TABLE: [i32; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0,
    5, 10, 10, -20, -20, 10, 10, 5,
    5, -5, -10, 0, 0, -10, -5, 5,
    0, 0, 0, 20, 20, 0, 0, 0,
    5, 5, 10, 25, 25, 10, 5, 5,
    10, 10, 20, 30, 30, 20, 10, 10,
    50, 50, 50, 50, 50, 50, 50, 50,
    0, 0, 0, 0, 0, 0, 0, 0,
];
const KNIGHT_TABLE: [i32; 64] = [
    -50, -40, -30, -30, -30, -30, -40, -50,
    -40, -20, 0, 5, 5, 0, -20, -40,
    -30, 5, 10, 15, 15, 10, 5, -30,
    -30, 0, 15, 20, 20, 15, 0, -30,
    -30, 5, 15, 20, 20, 15, 5, -30,
    -30, 0, 10, 15, 15, 10, 0, -30,
    -40, -20, 0, 0, 0, 0, -20, -40,
    -50, -40, -30, -30, -30, -30, -40, -50,
];
const BISHOP_TABLE: [i32; 64] = [
    -20, -10, -10, -10, -10, -10, -10, -20,
    -10, 5, 0, 0, 0, 0, 5, -10,
    -10, 10, 10, 10, 10, 10, 10, -10,
    -10, 0, 10, 10, 10, 10, 0, -10,
    -10, 5, 5, 10, 10, 5, 5, -10,
    -10, 0, 5, 10, 10, 5, 0, -10,
    -10, 0, 0, 0, 0, 0, 0, -10,
    -20, -10, -10, -10, -10, -10, -10, -20,
];
const ROOK_TABLE: [i32; 64] = [
    0, 0, 5, 10, 10, 5, 0, 0,
    -5, 0, 0, 0, 0, 0, 0, -5,
    -5, 0, 0, 0, 0, 0, 0, -5,
    -5, 0, 0, 0, 0, 0, 0, -5,
    -5, 0, 0, 0, 0, 0, 0, -5,
    -5, 0, 0, 0, 0, 0, 0, -5,
    5, 10, 10, 10, 10, 10, 10, 5,
    0, 0, 5, 10, 10, 5, 0, 0,
];
const QUEEN_TABLE: [i32; 64] = [
    -20, -10, -10, -5, -5, -10, -10, -20,
    -10, 0, 5, 0, 0, 5, 0, -10,
    -10, 5, 5, 5, 5, 5, 5, -10,
    -5, 0, 5, 5, 5, 5, 0, -5,
    0, 0, 5, 5, 5, 5, 0, -5,
    -10, 0, 5, 5, 5, 5, 0, -10,
    -10, 0, 0, 0, 0, 0, 0, -10,
    -20, -10, -10, -5, -5, -10, -10, -20,
];
const KING_TABLE: [i32; 64] = [
    20, 30, 10, 0, 0, 10, 30, 20,
    20, 20, 0, 0, 0, 0, 20, 20,
    -10, -20, -20, -20, -20, -20, -20, -10,
    -20, -30, -30, -40, -40, -30, -30, -20,
    -30, -40, -40, -50, -50, -40, -40, -30,
    -30, -40, -40, -50, -50, -40, -40, -30,
    -30, -40, -40, -50, -50, -40, -40, -30,
    -30, -40, -40, -50, -50, -40, -40, -30,
];
/// The king walks to the middle once the queens are gone (or nearly).
const KING_ENDGAME_TABLE: [i32; 64] = [
    -50, -30, -30, -30, -30, -30, -30, -50,
    -30, -30, 0, 0, 0, 0, -30, -30,
    -30, -10, 20, 30, 30, 20, -10, -30,
    -30, -10, 30, 40, 40, 30, -10, -30,
    -30, -10, 30, 40, 40, 30, -10, -30,
    -30, -10, 20, 30, 30, 20, -10, -30,
    -30, -20, -10, 0, 0, -10, -20, -30,
    -50, -40, -30, -20, -20, -30, -40, -50,
];

fn table_for(kind: PieceKind, endgame: bool) -> &'static [i32; 64] {
    match kind {
        PieceKind::Pawn => &PAWN_TABLE,
        PieceKind::Knight => &KNIGHT_TABLE,
        PieceKind::Bishop => &BISHOP_TABLE,
        PieceKind::Rook => &ROOK_TABLE,
        PieceKind::Queen => &QUEEN_TABLE,
        PieceKind::King => {
            if endgame {
                &KING_ENDGAME_TABLE
            } else {
                &KING_TABLE
            }
        }
    }
}

/// The position's worth in centipawns from the side to move: material and
/// piece-square tables, nothing fancier. Mate and stalemate are the
/// search's business, not this one's.
pub fn evaluate(position: &Position) -> i32 {
    let mut queens = 0;
    let mut heavy = 0;
    for piece in position.board.iter().flatten() {
        match piece.kind {
            PieceKind::Queen => {
                queens += 1;
                heavy += piece.kind.value();
            }
            PieceKind::Rook => heavy += piece.kind.value(),
            _ => {}
        }
    }
    let endgame = queens == 0 || heavy <= 2_600;
    let mut score = 0;
    for (i, piece) in position.board.iter().enumerate() {
        let Some(piece) = piece else { continue };
        // Black reads the table mirrored top to bottom.
        let square = if piece.color == Color::White { i } else { (7 - i / 8) * 8 + i % 8 };
        let worth = piece.kind.value() + table_for(piece.kind, endgame)[square];
        if piece.color == position.turn {
            score += worth;
        } else {
            score -= worth;
        }
    }
    score
}

/// Captures first, the most valuable victim by the least valuable
/// attacker (MVV-LVA), promotions with them: the ordering that makes
/// alpha-beta prune hard enough for depth 4 to stay quick.
fn order_moves(position: &Position, moves: &mut [Move]) {
    let rank = |mv: &Move| -> i32 {
        let mut score = 0;
        if let Some(victim) = position.piece_at(mv.to) {
            let attacker = position.piece_at(mv.from).map_or(0, |p| p.kind.value());
            score += 10 * victim.kind.value() - attacker / 10;
        } else if position.is_capture(*mv) {
            score += 10 * PieceKind::Pawn.value() - PieceKind::Pawn.value() / 10;
        }
        if let Some(kind) = mv.promotion {
            score += kind.value();
        }
        score
    };
    moves.sort_by_key(|mv| -rank(mv));
}

/// Negamax with alpha-beta. `ply` counts from the root, for mate distance.
fn search(position: &Position, depth: u32, ply: i32, mut alpha: i32, beta: i32) -> i32 {
    let mut moves = position.legal_moves();
    if moves.is_empty() {
        return if position.in_check(position.turn) { -MATE + ply } else { 0 };
    }
    if position.insufficient_material() || position.halfmove_clock >= 100 {
        return 0;
    }
    if depth == 0 {
        return evaluate(position);
    }
    order_moves(position, &mut moves);
    let mut best = i32::MIN / 2;
    for mv in moves {
        let score = -search(&position.make_move(mv), depth - 1, ply + 1, -beta, -alpha);
        if score > best {
            best = score;
        }
        if best > alpha {
            alpha = best;
        }
        if alpha >= beta {
            break;
        }
    }
    best
}

/// The engine's move in `position`, or `None` when the game there is over.
/// Easy is deterministic for a given `rng` state: about a third of the
/// time it plays a move picked at random (weighted away from the very
/// worst only by the one-ply scores it still looks at), and the rest of
/// the time the best one-ply move with noise on every score, so it
/// overlooks recaptures and mates a beginner would also miss. Medium and
/// Hard never touch the generator: same position, same move, always.
pub fn best_move(position: &Position, difficulty: Difficulty, rng: &mut Rng) -> Option<Move> {
    best_move_level(position, difficulty.level(), rng)
}

/// The engine's move at a Titans level 1-10: depth, noise and blunders
/// from [`Level`]. Level 10 plays the deepest, cleanest chess here.
pub fn best_move_level(position: &Position, level: Level, rng: &mut Rng) -> Option<Move> {
    if position.outcome().is_over() {
        return None;
    }
    let mut moves = position.legal_moves();
    if moves.is_empty() {
        return None;
    }
    order_moves(position, &mut moves);
    let depth = level.depth();
    let mut scored: Vec<(i32, Move)> = Vec::with_capacity(moves.len());
    let mut alpha = i32::MIN / 2;
    for mv in moves {
        let next = position.make_move(mv);
        let mut score = if depth <= 1 {
            -search(&next, 0, 1, i32::MIN / 2, i32::MAX / 2)
        } else {
            -search(&next, depth - 1, 1, i32::MIN / 2, -alpha)
        };
        if level.noise() > 0 {
            let span = (level.noise() * 2 + 1) as u64;
            score += rng.below(span) as i32 - level.noise();
        }
        if score > alpha {
            alpha = score;
        }
        scored.push((score, mv));
    }
    if level.blunder_in() > 0 && rng.below(level.blunder_in()) == 0 {
        // The blunder: any move but one that walks into immediate mate
        // when a saving move exists (even a beginner sees that much).
        let saving: Vec<Move> = scored.iter().filter(|(s, _)| *s > -MATE + 1_000).map(|(_, mv)| *mv).collect();
        if !saving.is_empty() {
            return Some(saving[rng.below(saving.len() as u64) as usize]);
        }
    }
    scored.into_iter().max_by_key(|(score, _)| *score).map(|(_, mv)| mv)
}

impl Game {
    /// The engine plays the side to move at `difficulty`; returns the SAN,
    /// or `None` when the game is already over.
    pub fn engine_move(&mut self, difficulty: Difficulty, rng: &mut Rng) -> Option<String> {
        self.engine_move_level(difficulty.level(), rng)
    }

    pub fn engine_move_level(&mut self, level: Level, rng: &mut Rng) -> Option<String> {
        let mv = best_move_level(&self.position, level, rng)?;
        self.apply(mv)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(fen: &str) -> Game {
        Game::from_fen(fen).unwrap_or_else(|| panic!("bad test FEN: {fen}"))
    }

    fn play(game: &mut Game, coordinate: &str) -> String {
        let mv = game
            .legal_moves()
            .into_iter()
            .find(|mv| mv.coordinate() == coordinate)
            .unwrap_or_else(|| panic!("{coordinate} is not legal in {}", game.position().to_fen()));
        game.apply(mv).expect("a legal move applies")
    }

    #[test]
    fn the_starting_position_has_twenty_moves_and_the_right_perft() {
        let start = Position::starting();
        assert_eq!(start.legal_moves().len(), 20);
        assert_eq!(perft(&start, 1), 20);
        assert_eq!(perft(&start, 2), 400);
        assert_eq!(perft(&start, 3), 8_902);
        assert_eq!(start.to_fen(), "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        assert_eq!(Position::from_fen(&start.to_fen()), Some(start));
    }

    #[test]
    fn castling_needs_empty_safe_squares_and_falls_with_the_rook() {
        // Both white castles ready.
        let mut g = game("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
        let castles: Vec<String> =
            g.legal_moves().iter().filter(|mv| g.position().is_castling(**mv)).map(|mv| mv.coordinate()).collect();
        assert_eq!(castles, ["e1g1", "e1c1"]);
        assert_eq!(play(&mut g, "e1g1"), "O-O");
        assert_eq!(g.position().piece_at(parse_square("f1").unwrap()).map(|p| p.kind), Some(PieceKind::Rook));
        assert_eq!(g.position().castling & (CASTLE_WHITE_KING | CASTLE_WHITE_QUEEN), 0);
        // Through check: the black rook on f8 covers f1, so O-O is refused
        // while O-O-O still stands.
        let g = game("5rk1/8/8/8/8/8/8/R3K2R w KQ - 0 1");
        let legal: Vec<String> = g.legal_moves().iter().map(|mv| mv.coordinate()).collect();
        assert!(!legal.contains(&"e1g1".to_string()), "{legal:?}");
        assert!(legal.contains(&"e1c1".to_string()), "{legal:?}");
        // In check: neither castle.
        let g = game("4r1k1/8/8/8/8/8/8/R3K2R w KQ - 0 1");
        assert!(g.in_check());
        assert!(g.legal_moves().iter().all(|mv| !g.position().is_castling(*mv)));
        // A rook taken on its corner takes the right with it.
        let mut g = game("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
        play(&mut g, "a1a8");
        assert_eq!(g.position().castling & CASTLE_BLACK_QUEEN, 0);
        assert_eq!(g.position().castling & CASTLE_WHITE_QUEEN, 0, "the rook moved, too");
        assert_ne!(g.position().castling & CASTLE_BLACK_KING, 0);
    }

    #[test]
    fn en_passant_takes_the_pawn_that_walked_two() {
        let mut g = Game::new();
        play(&mut g, "e2e4");
        play(&mut g, "a7a6");
        play(&mut g, "e4e5");
        play(&mut g, "d7d5");
        assert_eq!(g.position().en_passant, parse_square("d6"));
        assert_eq!(play(&mut g, "e5d6"), "exd6");
        assert_eq!(g.position().piece_at(parse_square("d5").unwrap()), None, "the taken pawn is gone");
        assert_eq!(g.position().piece_at(parse_square("d6").unwrap()).map(|p| p.kind), Some(PieceKind::Pawn));
        // And only on the move right after: a tempo later it is refused.
        let mut g = Game::new();
        play(&mut g, "e2e4");
        play(&mut g, "a7a6");
        play(&mut g, "e4e5");
        play(&mut g, "d7d5");
        play(&mut g, "g1f3");
        play(&mut g, "a6a5");
        assert!(g.legal_moves().iter().all(|mv| mv.coordinate() != "e5d6"));
    }

    #[test]
    fn promotion_offers_four_pieces_and_writes_san() {
        let mut g = game("8/P7/8/8/8/8/k6K/8 w - - 0 1");
        let promotions: Vec<String> =
            g.legal_moves_from(parse_square("a7").unwrap()).iter().map(|mv| mv.coordinate()).collect();
        assert_eq!(promotions, ["a7a8q", "a7a8r", "a7a8b", "a7a8n"]);
        assert_eq!(play(&mut g, "a7a8n"), "a8=N");
        assert_eq!(g.position().piece_at(parse_square("a8").unwrap()).map(|p| p.kind), Some(PieceKind::Knight));
    }

    #[test]
    fn scholars_mate_is_checkmate_and_san_says_so() {
        let mut g = Game::new();
        for mv in ["e2e4", "e7e5", "f1c4", "b8c6", "d1h5", "g8f6"] {
            play(&mut g, mv);
        }
        assert_eq!(play(&mut g, "h5f7"), "Qxf7#");
        assert_eq!(g.outcome(), Outcome::Checkmate { winner: Color::White });
        assert_eq!(g.san_history(), ["e4", "e5", "Bc4", "Nc6", "Qh5", "Nf6", "Qxf7#"]);
        assert!(g.legal_moves().is_empty());
        // Undo takes the mate back, and the game is on again.
        assert!(g.undo());
        assert_eq!(g.outcome(), Outcome::Ongoing);
        assert_eq!(g.turn(), Color::White);
    }

    #[test]
    fn stalemate_and_the_draws_are_declared() {
        // Black to move, not in check, nowhere to go.
        let g = game("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
        assert_eq!(g.outcome(), Outcome::Stalemate);
        // Bare kings, and king and bishop against king.
        assert_eq!(game("8/8/4k3/8/8/3K4/8/8 w - - 0 1").outcome(), Outcome::Draw(DrawReason::InsufficientMaterial));
        assert_eq!(
            game("8/8/4k3/8/8/3KB3/8/8 w - - 0 1").outcome(),
            Outcome::Draw(DrawReason::InsufficientMaterial)
        );
        // Bishops on the same colour: still dead. On opposite colours: play on.
        assert_eq!(
            game("8/8/4kb2/8/8/3KB3/8/8 w - - 0 1").outcome(),
            Outcome::Draw(DrawReason::InsufficientMaterial)
        );
        assert_eq!(game("8/8/4k1b1/8/8/3KB3/8/8 w - - 0 1").outcome(), Outcome::Ongoing);
        // The fifty-move clock at 100 plies.
        let mut g = game("8/8/4k3/8/8/3K4/8/7R w - - 99 60");
        assert_eq!(g.outcome(), Outcome::Ongoing);
        play(&mut g, "h1h2");
        assert_eq!(g.outcome(), Outcome::Draw(DrawReason::FiftyMove));
    }

    #[test]
    fn threefold_repetition_ends_the_game() {
        let mut g = Game::new();
        for _ in 0..2 {
            for mv in ["g1f3", "g8f6", "f3g1", "f6g8"] {
                play(&mut g, mv);
            }
        }
        assert_eq!(g.outcome(), Outcome::Draw(DrawReason::ThreefoldRepetition));
        assert_eq!(g.plies(), 8);
        // One shuffle short of it, the game is still on.
        let mut g = Game::new();
        for mv in ["g1f3", "g8f6", "f3g1", "f6g8", "g1f3"] {
            play(&mut g, mv);
        }
        assert_eq!(g.outcome(), Outcome::Ongoing);
    }

    #[test]
    fn san_disambiguates_between_two_knights() {
        // Knights on b1 and f3 can both reach d2; the file tells them apart.
        let g = game("4k3/8/8/8/8/5N2/8/1N2K3 w - - 0 1");
        let from_b1 = g.legal_moves().into_iter().find(|mv| mv.coordinate() == "b1d2").unwrap();
        let from_f3 = g.legal_moves().into_iter().find(|mv| mv.coordinate() == "f3d2").unwrap();
        assert_eq!(san(g.position(), from_b1), "Nbd2");
        assert_eq!(san(g.position(), from_f3), "Nfd2");
    }

    #[test]
    fn fen_round_trips_and_refuses_nonsense() {
        for fen in [
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        ] {
            let position = Position::from_fen(fen).unwrap_or_else(|| panic!("{fen}"));
            assert_eq!(position.to_fen(), fen);
        }
        for fen in ["", "8/8/8/8/8/8/8/8 w - -", "4k3/8/8/8/8/8/8/8 w - -", "4k3/8/8/8/8/8/8/4K2P w - -"] {
            assert_eq!(Position::from_fen(fen), None, "{fen}");
        }
    }

    #[test]
    fn the_engine_finds_mate_in_one() {
        // Qxf7 is mate (the scholar's pattern), at every difficulty that
        // looks honestly; Easy may blunder, so it is not asked.
        let g = game("r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 0 1");
        for difficulty in [Difficulty::Medium, Difficulty::Hard] {
            let mut rng = Rng::new(7);
            let mv = best_move(g.position(), difficulty, &mut rng).expect("a move");
            assert_eq!(mv.coordinate(), "h5f7", "{difficulty:?}");
        }
        // A back-rank mate for Black, too: Rd1 is mate behind the pawns.
        let g = game("3r2k1/5ppp/8/8/8/8/5PPP/6K1 b - - 0 1");
        let mut rng = Rng::new(7);
        let mv = best_move(g.position(), Difficulty::Hard, &mut rng).expect("a move");
        assert_eq!(mv.coordinate(), "d8d1");
    }

    #[test]
    fn the_engine_takes_a_hanging_queen_and_easy_is_seeded() {
        // Black's queen hangs on d5 to the pawn on e4, undefended.
        let g = game("4k3/8/8/3q4/4P3/8/8/4K3 w - - 0 1");
        let mut rng = Rng::new(1);
        let mv = best_move(g.position(), Difficulty::Hard, &mut rng).expect("a move");
        assert_eq!(mv.coordinate(), "e4d5");
        // Easy: the same seed and position give the same move, every time.
        let start = Position::starting();
        let first = best_move(&start, Difficulty::Easy, &mut Rng::new(42));
        let second = best_move(&start, Difficulty::Easy, &mut Rng::new(42));
        assert_eq!(first, second);
        assert!(first.is_some_and(|mv| start.is_legal(mv)));
        // And a whole Easy game against itself ends legally: every move
        // the engine picks is legal, and the game reaches an outcome or
        // the ply cap without panicking.
        let mut g = Game::new();
        let mut rng = Rng::new(99);
        for _ in 0..200 {
            if g.outcome().is_over() {
                break;
            }
            assert!(g.engine_move(Difficulty::Easy, &mut rng).is_some());
        }
    }

    #[test]
    fn titans_levels_presets_and_mapping() {
        assert_eq!(Level::BEGINNER.0, 2);
        assert_eq!(Level::INTERMEDIATE.0, 5);
        assert_eq!(Level::ADVANCED.0, 8);
        assert_eq!(Level::new(0).0, 1);
        assert_eq!(Level::new(99).0, 10);
        assert!(Level(10).depth() > Level(1).depth());
        assert!(Level(1).noise() > Level(10).noise());
        assert_eq!(Level(10).noise(), 0);
        assert_eq!(Difficulty::Easy.level(), Level::BEGINNER);
        assert_eq!(PieceSet::ALL.len(), 4);
        assert_eq!(BoardStyle::ALL.len(), 3);
        // Level 10 finds the mate; level 1 still moves legally.
        let g = game("r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 0 1");
        let mv = best_move_level(g.position(), Level(10), &mut Rng::new(3)).unwrap();
        assert_eq!(mv.coordinate(), "h5f7");
        let start = Position::starting();
        let mv = best_move_level(&start, Level(1), &mut Rng::new(3)).unwrap();
        assert!(start.is_legal(mv));
    }

    #[test]
    fn captured_pieces_and_material_are_counted() {
        let mut g = Game::new();
        play(&mut g, "e2e4");
        play(&mut g, "d7d5");
        play(&mut g, "e4d5");
        assert_eq!(g.captured_by(Color::White), [PieceKind::Pawn]);
        assert_eq!(g.captured_by(Color::Black), []);
        assert_eq!(g.material_balance(), 100);
    }
}

pub mod window {
    use super::{
        BoardStyle, Color, Difficulty, Game, Level, Move, Outcome, Piece, PieceKind, PieceSet, Rng,
        Square, best_move_level, file_of, rank_of,
    };
    use crate::fb::{Framebuffer, Icon, Rect};
    use crate::kit::{self, Button, Effect, Form, Key, Mods, Press};
    use crate::paint::{Mark, Menu, MenuEntry};
    use crate::text::Fonts;
    use crate::theme::{Era, Theme, rgb};
    use crate::window::{self, ButtonLook, Frame, TitleButton, TitleLook};

    pub const TITLE: &str = "Chess Titans";
    pub const MENUS: [&str; 2] = ["&Game", "&Help"];

    /// The board with its wooden rim, the side panel (captured pieces and
    /// the move list) and the status line under both. Fixed size, as the
    /// classic programs' windows were.
    const SQUARE: i32 = 52;
    const BOARD: Rect = Rect::new(window::FRAME, window::CLIENT_Y_WITH_MENU, 8 * SQUARE + 16, 8 * SQUARE + 16);
    const PANEL: Rect = Rect::new(BOARD.right() + 8, BOARD.y, 184, BOARD.h);
    const STATUS_H: i32 = 18;
    pub const SIZE: (i32, i32) = (PANEL.right() + window::FRAME, BOARD.bottom() + STATUS_H + window::FRAME);

    const LIGHT_SQUARE: u32 = 0xFFF0_D9B5;
    const DARK_SQUARE: u32 = 0xFFB5_8863;
    #[cfg(test)]
    const RIM: u32 = 0xFF7A_4A28;
    const RIM_EDGE: u32 = 0xFF5C_3719;
    const GOLD: u32 = 0xFFF6_C453;
    const TARGET: u32 = 0xFF64_6F40;
    const ALARM: u32 = 0xFFE0_4030;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Command {
        NewGame,
        NewGameHuman,
        Difficulty(Difficulty),
        Level(Level),
        LevelNext,
        LevelPrev,
        Undo,
        Resign,
        Statistics,
        Options,
        ChangeAppearance,
        PieceSet(PieceSet),
        BoardStyle(BoardStyle),
        FlipBoard,
        PlayAs(Color),
        Sound,
        Exit,
        HelpTopics,
        About,
    }

    impl Command {
        fn label(self) -> &'static str {
            match self {
                Self::NewGame => "&New Game Against Computer\tF2",
                Self::NewGameHuman => "New Game Against &Human\tF3",
                Self::Difficulty(Difficulty::Easy) => "&Beginner (level 2)",
                Self::Difficulty(Difficulty::Medium) => "&Intermediate (level 5)",
                Self::Difficulty(Difficulty::Hard) => "&Advanced (level 8)",
                Self::Level(level) => match level.0 {
                    1 => "Level &1 (easiest)",
                    10 => "Level 1&0 (hardest)",
                    _ => "Level",
                },
                Self::LevelNext => "Level &Up",
                Self::LevelPrev => "Level &Down",
                Self::Undo => "&Undo\tCtrl+Z",
                Self::Resign => "&Resign",
                Self::Statistics => "S&tatistics\tF4",
                Self::Options => "&Options\tF5",
                Self::ChangeAppearance => "Change &Appearance\tF7",
                Self::PieceSet(PieceSet::Porcelain) => "Pieces: &Porcelain",
                Self::PieceSet(PieceSet::FrostedGlass) => "Pieces: &Frosted Glass",
                Self::PieceSet(PieceSet::Wood) => "Pieces: &Wood",
                Self::PieceSet(PieceSet::BlackAndGold) => "Pieces: Black & &Gold",
                Self::BoardStyle(BoardStyle::Porcelain) => "Board: P&orcelain",
                Self::BoardStyle(BoardStyle::Marble) => "Board: &Marble",
                Self::BoardStyle(BoardStyle::Wood) => "Board: W&ood",
                Self::FlipBoard => "&Flip Board",
                Self::PlayAs(Color::White) => "Play as &White",
                Self::PlayAs(Color::Black) => "Play as &Black",
                Self::Sound => "&Sound",
                Self::Exit => "E&xit",
                Self::HelpTopics => "&Help Topics\tF1",
                Self::About => "&About Chess Titans",
            }
        }
    }

    const GAME_MENU: &[Option<Command>] = &[
        Some(Command::NewGame),
        Some(Command::NewGameHuman),
        None,
        Some(Command::Difficulty(Difficulty::Easy)),
        Some(Command::Difficulty(Difficulty::Medium)),
        Some(Command::Difficulty(Difficulty::Hard)),
        Some(Command::LevelPrev),
        Some(Command::LevelNext),
        None,
        Some(Command::Undo),
        Some(Command::Resign),
        Some(Command::Statistics),
        Some(Command::Options),
        Some(Command::ChangeAppearance),
        Some(Command::PieceSet(PieceSet::Porcelain)),
        Some(Command::PieceSet(PieceSet::FrostedGlass)),
        Some(Command::PieceSet(PieceSet::Wood)),
        Some(Command::PieceSet(PieceSet::BlackAndGold)),
        Some(Command::BoardStyle(BoardStyle::Porcelain)),
        Some(Command::BoardStyle(BoardStyle::Marble)),
        Some(Command::BoardStyle(BoardStyle::Wood)),
        None,
        Some(Command::FlipBoard),
        Some(Command::PlayAs(Color::White)),
        Some(Command::PlayAs(Color::Black)),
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

    /// The command a menu row runs (`None`: a separator or no such row), as
    /// the host's menu tracker reports the row the person chose.
    pub fn command_at(menu: usize, row: usize) -> Option<Command> {
        entries(menu).get(row).copied().flatten()
    }

    /// The program's own sounds: short, soft synthesized tones (no
    /// Microsoft samples), gentle on purpose. The host plays them from
    /// memory.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Cue {
        Select,
        Move,
        Capture,
        Check,
        Refused,
        Win,
        Lose,
        Draw,
    }

    impl Cue {
        pub fn wave(self) -> &'static [u8] {
            static SELECT: [u8; 44 + 883] = melody(&[(784, 40)]);
            static MOVE: [u8; 44 + 2205] = melody(&[(440, 60), (587, 40)]);
            static CAPTURE: [u8; 44 + 2426] = melody(&[(392, 50), (523, 60)]);
            static CHECK: [u8; 44 + 3087] = melody(&[(880, 70), (880, 70)]);
            static REFUSED: [u8; 44 + 1985] = melody(&[(196, 90)]);
            static WIN: [u8; 44 + 11025] = melody(&[(523, 110), (659, 110), (784, 110), (1047, 170)]);
            static LOSE: [u8; 44 + 8600] = melody(&[(392, 110), (330, 110), (262, 170)]);
            static DRAW: [u8; 44 + 6175] = melody(&[(523, 110), (494, 170)]);
            match self {
                Self::Select => &SELECT,
                Self::Move => &MOVE,
                Self::Capture => &CAPTURE,
                Self::Check => &CHECK,
                Self::Refused => &REFUSED,
                Self::Win => &WIN,
                Self::Lose => &LOSE,
                Self::Draw => &DRAW,
            }
        }
    }

    /// A RIFF/WAVE of triangle tones at 22,050 Hz, 8-bit mono, low
    /// amplitude with a short fade on each note so nothing clicks.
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

    /// What the program remembers between runs.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Statistics {
        pub played: u32,
        pub won: u32,
        pub lost: u32,
        pub drawn: u32,
        /// (played, won, lost, drawn) per level 1-10.
        pub per_level: [(u32, u32, u32, u32); 10],
    }

    /// The pieces, drawn by code. The kit's stored fonts are code page
    /// 1252 and friends: they hold no chess glyphs (U+2654 and on would
    /// fall back to '?'), and at 11 px they would be unreadable anyway,
    /// so each piece is a 24x24 mask of our own drawing ('#' body, 'o'
    /// detail cut), painted at twice size on the board and once in the
    /// captured trays and the icon, with a one-pixel outline grown around
    /// the silhouette. Ivory with a dark outline for White, near-black
    /// with ivory detail for Black: the same masks, so the two armies
    /// read as one set.
    const PAWN: [&str; 24] = [
        "........................",
        "........########........",
        ".......##########.......",
        ".......##########.......",
        ".......##########.......",
        "........########........",
        "......############......",
        ".....##############.....",
        "......############......",
        ".......##########.......",
        ".......##########.......",
        "......############......",
        "......############......",
        ".....##############.....",
        ".....##############.....",
        "....################....",
        "....################....",
        "....################....",
        "....################....",
        "....################....",
        "....################....",
        "...##################...",
        "..####################..",
        "..####################..",
    ];
    const KNIGHT: [&str; 24] = [
        "........................",
        "..............##........",
        ".............####.......",
        "............######......",
        "...........########.....",
        "..........#########.....",
        ".........##########.....",
        "........####o#####......",
        ".......############.....",
        ".....##############.....",
        "...################.....",
        "..###o##############....",
        "..##################....",
        "....################....",
        "......##############....",
        "......###############...",
        ".....################...",
        "....#################...",
        "...##################...",
        "....################....",
        "....################....",
        "...##################...",
        "..####################..",
        "..####################..",
    ];
    const BISHOP: [&str; 24] = [
        "........................",
        "...........##...........",
        "..........####..........",
        ".........######.........",
        "........########........",
        ".......##########.......",
        "......############......",
        "......#####oo#####......",
        ".....#####oooo#####.....",
        ".....####oo########.....",
        ".....###oo#########.....",
        ".....##oo##########.....",
        ".....##############.....",
        "......############......",
        ".....##############.....",
        "....################....",
        ".....##############.....",
        "......############......",
        ".....##############.....",
        "....################....",
        "....################....",
        "...##################...",
        "..####################..",
        "..####################..",
    ];
    const ROOK: [&str; 24] = [
        "........................",
        "....####..####..####....",
        "....####..####..####....",
        "....################....",
        "....################....",
        ".....##############.....",
        "......############......",
        "......############......",
        "......############......",
        "......############......",
        "......############......",
        "......############......",
        ".....##############.....",
        ".....##############.....",
        "....################....",
        "....################....",
        "....################....",
        "....################....",
        "....################....",
        "....################....",
        "....################....",
        "...##################...",
        "..####################..",
        "..####################..",
    ];
    const QUEEN: [&str; 24] = [
        "...##...##...##...##....",
        "..####.####.####.####...",
        "..####.####.####.####...",
        "..###################...",
        "...##o####o####o####....",
        "....################....",
        ".....##############.....",
        "......############......",
        "......############......",
        ".....##############.....",
        ".....##############.....",
        "....################....",
        "....################....",
        "...##################...",
        "...##################...",
        "....################....",
        ".....##############.....",
        "......############......",
        ".....##############.....",
        "....################....",
        "....################....",
        "...##################...",
        "..####################..",
        "..####################..",
    ];
    const KING: [&str; 24] = [
        "..........####..........",
        "..........####..........",
        "........########........",
        "........########........",
        "..........####..........",
        ".....##############.....",
        "....################....",
        "....################....",
        ".....##############.....",
        "......############......",
        "......############......",
        ".....##############.....",
        ".....##############.....",
        "....################....",
        "....################....",
        "...##################...",
        "....################....",
        ".....##############.....",
        "......############......",
        "....################....",
        "....################....",
        "...##################...",
        "..####################..",
        "..####################..",
    ];

    fn mask(kind: PieceKind) -> &'static [&'static str; 24] {
        match kind {
            PieceKind::Pawn => &PAWN,
            PieceKind::Knight => &KNIGHT,
            PieceKind::Bishop => &BISHOP,
            PieceKind::Rook => &ROOK,
            PieceKind::Queen => &QUEEN,
            PieceKind::King => &KING,
        }
    }

    /// Paints one piece with its mask's top-left at (x, y), each mask
    /// pixel `scale` square.
    fn draw_piece(fb: &mut Framebuffer, piece: Piece, x: i32, y: i32, scale: i32) {
        draw_piece_set(fb, piece, x, y, scale, PieceSet::Porcelain);
    }

    fn draw_piece_set(fb: &mut Framebuffer, piece: Piece, x: i32, y: i32, scale: i32, set: PieceSet) {
        let rows = mask(piece.kind);
        let cell = |cx: i32, cy: i32| -> u8 {
            if (0..24).contains(&cx) && (0..24).contains(&cy) {
                rows[cy as usize].as_bytes()[cx as usize]
            } else {
                b'.'
            }
        };
        let (white, black, light_detail) = set.colors();
        let (fill, outline, detail) = match piece.color {
            Color::White => (white, rgb(0x1e1914), rgb(0x1e1914)),
            Color::Black => (black, rgb(0x0f0c0a), light_detail),
        };
        for cy in 0..24 {
            for cx in 0..24 {
                let color = match cell(cx, cy) {
                    b'#' => Some(fill),
                    b'o' => Some(detail),
                    _ => {
                        let near = (-1..=1).any(|dy| {
                            (-1..=1).any(|dx| matches!(cell(cx + dx, cy + dy), b'#' | b'o'))
                        });
                        near.then_some(outline)
                    }
                };
                if let Some(color) = color {
                    fb.fill(Rect::new(x + cx * scale, y + cy * scale, scale, scale), color);
                }
            }
        }
    }

    /// The program's own picture, drawn here (a white knight on a chequered
    /// board): 32x32, shrunk for 16. Six colours, inside the icon
    /// resource's sixteen.
    pub fn program_icon(size: i32) -> Icon {
        let mut fb = Framebuffer::new(32, 32, 0);
        for row in 0..4 {
            for col in 0..4 {
                let color = if (row + col) % 2 == 0 { LIGHT_SQUARE } else { DARK_SQUARE };
                fb.fill(Rect::new(col * 8, row * 8, 8, 8), color);
            }
        }
        fb.frame(Rect::new(0, 0, 32, 32), RIM_EDGE, RIM_EDGE);
        draw_piece(&mut fb, Piece::new(Color::White, PieceKind::Knight), 4, 4, 1);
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

    /// `a` moved `percent` of the way to `b`, channel by channel: the
    /// tints for the selected square, the last move and check.
    fn mix(a: u32, b: u32, percent: u32) -> u32 {
        let channel = |shift: u32| {
            let (x, y) = ((a >> shift) & 0xff, (b >> shift) & 0xff);
            (x * (100 - percent) + y * percent) / 100
        };
        0xff00_0000 | (channel(16) << 16) | (channel(8) << 8) | channel(0)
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

    fn ring(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, color: u32) {
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                let d = (x - cx) * (x - cx) + (y - cy) * (y - cy);
                if d <= r * r && d > (r - 3) * (r - 3) {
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
        Finished,
        /// A pawn reached the last rank: which piece it becomes.
        Promotion { from: Square, to: Square },
    }

    /// How a finished game was written into the statistics, so Undo can
    /// write it back out again.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Recorded {
        Win,
        Loss,
        Draw,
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
                (Key::Other(0x72), false, false) => Some(MenuAction::Run(Command::NewGameHuman)),
                (Key::Other(0x73), false, false) => Some(MenuAction::Run(Command::Statistics)),
                (Key::Other(0x74), false, false) => Some(MenuAction::Run(Command::Options)),
                (Key::Other(0x76), false, false) => Some(MenuAction::Run(Command::ChangeAppearance)),
                _ => None,
            }
        }
    }

    pub struct ChessWindow {
        pub era: Era,
        pub game: Game,
        /// The side the person plays; the engine plays the other.
        pub player: Color,
        pub difficulty: Difficulty,
        /// The Titans level 1-10 the engine plays at.
        pub level: Level,
        /// Two people share the board; the engine sits out.
        pub versus_human: bool,
        /// The side that resigned, ending the game.
        pub resigned: Option<Color>,
        pub piece_set: PieceSet,
        pub board_style: BoardStyle,
        /// Black at the bottom. Follows the player's colour until flipped
        /// by hand.
        pub flipped: bool,
        pub stats: Statistics,
        pub sound: bool,
        menus: MenuBar,
        active: bool,
        pressed: Option<Part>,
        selected: Option<Square>,
        targets: Vec<Move>,
        /// Every move played, for the last-move tint and undo.
        moves: Vec<Move>,
        /// The engine is to move: the host's timer calls [`Self::tick_ai`]
        /// a beat later, so the player's move paints first.
        pending_ai: bool,
        overlay: Option<Overlay>,
        recorded: Option<Recorded>,
        rng: Rng,
        events: Vec<Event>,
        icon: Icon,
    }

    /// Where a square is painted, given which colour sits at the bottom.
    fn square_rect(sq: Square, flipped: bool) -> Rect {
        let (file, rank) = (file_of(sq), rank_of(sq));
        let (col, row) = if flipped { (7 - file, rank) } else { (file, 7 - rank) };
        Rect::new(BOARD.x + 8 + col * SQUARE, BOARD.y + 8 + row * SQUARE, SQUARE, SQUARE)
    }

    /// The four promotion choices' boxes, queen first.
    fn promotion_rects() -> [Rect; 4] {
        let w = 4 * 56 + 16;
        let x = (SIZE.0 - w) / 2 + 8;
        let y = (SIZE.1 - 92) / 2 + 28;
        std::array::from_fn(|i| Rect::new(x + i as i32 * 56, y, 52, 52))
    }

    const PROMOTIONS: [PieceKind; 4] =
        [PieceKind::Queen, PieceKind::Knight, PieceKind::Rook, PieceKind::Bishop];

    impl ChessWindow {
        /// A fresh window: the person plays White at Medium until the
        /// settings say otherwise (`apply_settings` right after).
        pub fn new(era: Era, seed: u64, stats: Statistics, sound: bool) -> Self {
            Self {
                era,
                game: Game::new(),
                player: Color::White,
                difficulty: Difficulty::Medium,
                level: Level::INTERMEDIATE,
                versus_human: false,
                resigned: None,
                piece_set: PieceSet::Porcelain,
                board_style: BoardStyle::Wood,
                flipped: false,
                stats,
                sound,
                menus: MenuBar::default(),
                active: true,
                pressed: None,
                selected: None,
                targets: Vec::new(),
                moves: Vec::new(),
                pending_ai: false,
                overlay: None,
                recorded: None,
                rng: Rng::new(seed),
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

        /// The settings file's text: the statistics, then the options.
        /// Lines of the person's own in `existing` are kept; ours are
        /// replaced.
        pub fn settings_merged_into(&self, existing: &str) -> String {
            const OURS: [&str; 13] = [
                "played", "won", "lost", "drawn", "difficulty", "color", "flipped", "sound", "level",
                "versus", "piece_set", "board_style", "per_level",
            ];
            let mut out = String::new();
            for line in existing.lines() {
                let key = line.split('=').next().map(str::trim).unwrap_or("");
                if !line.starts_with('#') && !OURS.contains(&key) && !line.trim().is_empty() {
                    out.push_str(line);
                    out.push_str("\r\n");
                }
            }
            out.push_str(&format!(
                "played = {}\r\nwon = {}\r\nlost = {}\r\ndrawn = {}\r\n",
                self.stats.played, self.stats.won, self.stats.lost, self.stats.drawn
            ));
            out.push_str(&format!("difficulty = {}\r\n", self.difficulty.setting()));
            out.push_str(&format!("level = {}\r\n", self.level.0));
            out.push_str(if self.versus_human { "versus = human\r\n" } else { "versus = computer\r\n" });
            out.push_str(&format!("piece_set = {}\r\n", self.piece_set.word()));
            out.push_str(&format!("board_style = {}\r\n", self.board_style.word()));
            let per_level: Vec<String> = self
                .stats
                .per_level
                .iter()
                .map(|(p, w, l, d)| format!("{p}/{w}/{l}/{d}"))
                .collect();
            out.push_str(&format!("per_level = {}\r\n", per_level.join(",")));
            out.push_str(if self.player == Color::White { "color = white\r\n" } else { "color = black\r\n" });
            out.push_str(if self.flipped { "flipped = on\r\n" } else { "flipped = off\r\n" });
            out.push_str(if self.sound { "sound = on\r\n" } else { "sound = off\r\n" });
            out
        }

        /// Reads the settings file: statistics and options, defaults for
        /// the rest. On a fresh game, playing Black puts Black at the
        /// bottom (unless the file says how the board stood) and sets the
        /// engine thinking.
        pub fn apply_settings(&mut self, text: &str) {
            let mut saw_flipped = false;
            for line in text.lines() {
                let Some((key, value)) = line.split_once('=') else { continue };
                let (key, value) = (key.trim(), value.trim());
                match key {
                    "played" => self.stats.played = value.parse().unwrap_or(self.stats.played),
                    "won" => self.stats.won = value.parse().unwrap_or(self.stats.won),
                    "lost" => self.stats.lost = value.parse().unwrap_or(self.stats.lost),
                    "drawn" => self.stats.drawn = value.parse().unwrap_or(self.stats.drawn),
                    "difficulty" => {
                        if let Some(difficulty) = Difficulty::from_setting(value) {
                            self.difficulty = difficulty;
                            self.level = difficulty.level();
                        }
                    }
                    "level" => {
                        if let Ok(level) = value.parse::<u8>() {
                            self.level = Level::new(level);
                        }
                    }
                    "versus" => self.versus_human = value == "human",
                    "piece_set" => {
                        if let Some(set) = PieceSet::from_word(value) {
                            self.piece_set = set;
                        }
                    }
                    "board_style" => {
                        if let Some(style) = BoardStyle::from_word(value) {
                            self.board_style = style;
                        }
                    }
                    "per_level" => {
                        for (slot, part) in self.stats.per_level.iter_mut().zip(value.split(',')) {
                            let nums: Vec<u32> =
                                part.split('/').filter_map(|n| n.parse().ok()).collect();
                            if nums.len() == 4 {
                                *slot = (nums[0], nums[1], nums[2], nums[3]);
                            }
                        }
                    }
                    "color" => match value {
                        "white" => self.player = Color::White,
                        "black" => self.player = Color::Black,
                        _ => {}
                    },
                    "flipped" => {
                        saw_flipped = true;
                        self.flipped = value == "on";
                    }
                    "sound" => match value {
                        "on" => self.sound = true,
                        "off" => self.sound = false,
                        _ => {}
                    },
                    _ => {}
                }
            }
            if self.game.plies() == 0 {
                if !saw_flipped {
                    self.flipped = self.player == Color::Black;
                }
                self.pending_ai =
                    !self.versus_human && self.player == Color::Black && !self.game.outcome().is_over();
            }
        }

        /// A game given up counts as a loss, once, when the next one
        /// starts, if it had really begun (a full round played).
        fn abandon(&mut self) {
            if !self.versus_human
                && self.resigned.is_none()
                && self.recorded.is_none()
                && self.game.plies() >= 2
                && !self.game.outcome().is_over()
            {
                self.stats.played += 1;
                self.stats.lost += 1;
                let slot = &mut self.stats.per_level[usize::from(self.level.0 - 1)];
                slot.0 += 1;
                slot.2 += 1;
                self.events.push(Event::SettingsChanged);
            }
        }

        pub fn new_game(&mut self, seed: u64) {
            self.abandon();
            self.game = Game::new();
            self.rng = Rng::new(seed);
            self.selected = None;
            self.targets.clear();
            self.moves.clear();
            self.overlay = None;
            self.recorded = None;
            self.resigned = None;
            self.pending_ai = !self.versus_human && self.player == Color::Black;
        }

        /// Resigns for the side to move (against the computer, the
        /// player). Recorded as a loss at the current level.
        pub fn resign(&mut self) -> bool {
            if self.resigned.is_some() || self.game.outcome().is_over() {
                return false;
            }
            let loser = if self.versus_human { self.game.turn() } else { self.player };
            self.resigned = Some(loser);
            self.pending_ai = false;
            if !self.versus_human && self.recorded.is_none() {
                self.stats.played += 1;
                self.stats.lost += 1;
                let slot = &mut self.stats.per_level[usize::from(self.level.0 - 1)];
                slot.0 += 1;
                slot.2 += 1;
                self.recorded = Some(Recorded::Loss);
                self.events.push(Event::SettingsChanged);
            }
            self.overlay = Some(Overlay::Finished);
            self.cue(Cue::Lose);
            true
        }

        /// Whether the engine is waiting to move (the host's timer).
        pub fn ai_pending(&self) -> bool {
            self.pending_ai
        }

        /// The engine's move, when its timer ticks. True when the board
        /// changed and wants repainting.
        pub fn tick_ai(&mut self) -> bool {
            if !self.pending_ai {
                return false;
            }
            self.pending_ai = false;
            if self.game.outcome().is_over() || self.game.turn() == self.player {
                return true;
            }
            let Some(mv) = best_move_level(self.game.position(), self.level, &mut self.rng) else {
                return true;
            };
            self.play(mv);
            true
        }

        /// Plays a move for whoever is to move, sounds and all, and
        /// settles the game if it ended.
        fn play(&mut self, mv: Move) {
            let capture = self.game.position().is_capture(mv);
            if self.game.apply(mv).is_none() {
                return;
            }
            self.moves.push(mv);
            self.selected = None;
            self.targets.clear();
            if self.game.outcome().is_over() {
                self.finish();
            } else if self.game.in_check() {
                self.cue(Cue::Check);
            } else if capture {
                self.cue(Cue::Capture);
            } else {
                self.cue(Cue::Move);
            }
        }

        fn finish(&mut self) {
            let outcome = self.game.outcome();
            let recorded = match outcome {
                Outcome::Checkmate { winner } if winner == self.player => Recorded::Win,
                Outcome::Checkmate { .. } => Recorded::Loss,
                _ => Recorded::Draw,
            };
            if !self.versus_human && self.recorded.is_none() {
                self.stats.played += 1;
                let slot = &mut self.stats.per_level[usize::from(self.level.0 - 1)];
                slot.0 += 1;
                match recorded {
                    Recorded::Win => {
                        self.stats.won += 1;
                        slot.1 += 1;
                    }
                    Recorded::Loss => {
                        self.stats.lost += 1;
                        slot.2 += 1;
                    }
                    Recorded::Draw => {
                        self.stats.drawn += 1;
                        slot.3 += 1;
                    }
                }
                self.recorded = Some(recorded);
                self.events.push(Event::SettingsChanged);
            }
            self.overlay = Some(Overlay::Finished);
            self.cue(match recorded {
                Recorded::Win => Cue::Win,
                Recorded::Loss => Cue::Lose,
                Recorded::Draw => Cue::Draw,
            });
        }

        /// Takes back the last round: the engine's answer and the player's
        /// move (one ply when the engine has not answered yet, or the
        /// player's move ended the game).
        pub fn undo(&mut self) -> bool {
            if !self.game.can_undo() {
                return false;
            }
            if let Some(recorded) = self.recorded.take() {
                self.stats.played = self.stats.played.saturating_sub(1);
                let slot = &mut self.stats.per_level[usize::from(self.level.0 - 1)];
                slot.0 = slot.0.saturating_sub(1);
                match recorded {
                    Recorded::Win => {
                        self.stats.won = self.stats.won.saturating_sub(1);
                        slot.1 = slot.1.saturating_sub(1);
                    }
                    Recorded::Loss => {
                        self.stats.lost = self.stats.lost.saturating_sub(1);
                        slot.2 = slot.2.saturating_sub(1);
                    }
                    Recorded::Draw => {
                        self.stats.drawn = self.stats.drawn.saturating_sub(1);
                        slot.3 = slot.3.saturating_sub(1);
                    }
                }
                self.events.push(Event::SettingsChanged);
            }
            self.pending_ai = false;
            self.overlay = None;
            self.resigned = None;
            self.selected = None;
            self.targets.clear();
            if self.versus_human {
                if self.game.undo() {
                    self.moves.pop();
                }
                self.cue(Cue::Move);
                return true;
            }
            for _ in 0..2 {
                if !self.game.undo() {
                    break;
                }
                self.moves.pop();
                if self.game.turn() == self.player {
                    break;
                }
            }
            // Playing Black with only the engine's first move to take back
            // leaves the engine to move again.
            self.pending_ai = self.game.turn() != self.player && !self.game.outcome().is_over();
            self.cue(Cue::Move);
            true
        }

        pub fn menu(&self, index: usize) -> Menu {
            let entries = entries(index)
                .iter()
                .map(|entry| match entry {
                    Some(cmd) => MenuEntry {
                        disabled: (*cmd == Command::Undo && !self.game.can_undo())
                            || (*cmd == Command::Resign
                                && (self.resigned.is_some() || self.game.outcome().is_over())),
                        mark: match cmd {
                            Command::Difficulty(d) if d.level() == self.level => Some(Mark::Bullet),
                            Command::PieceSet(set) if *set == self.piece_set => Some(Mark::Bullet),
                            Command::BoardStyle(style) if *style == self.board_style => {
                                Some(Mark::Bullet)
                            }
                            Command::PlayAs(color) if *color == self.player => Some(Mark::Check),
                            Command::Sound if self.sound => Some(Mark::Check),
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
                Command::Difficulty(difficulty) => {
                    self.difficulty = difficulty;
                    self.level = difficulty.level();
                    self.events.push(Event::SettingsChanged);
                }
                Command::Level(level) => {
                    self.level = level;
                    self.events.push(Event::SettingsChanged);
                }
                Command::LevelNext => {
                    self.level = Level::new(self.level.0 + 1);
                    self.events.push(Event::SettingsChanged);
                }
                Command::LevelPrev => {
                    self.level = Level::new(self.level.0.saturating_sub(1));
                    self.events.push(Event::SettingsChanged);
                }
                Command::NewGameHuman => {
                    self.versus_human = true;
                    self.events.push(Event::SettingsChanged);
                    let seed = self.rng.next_u64();
                    self.new_game(seed);
                }
                Command::Resign => {
                    self.resign();
                }
                Command::Statistics => self.overlay = Some(Overlay::Statistics),
                Command::Options => self.overlay = Some(Overlay::Options),
                Command::ChangeAppearance => self.overlay = Some(Overlay::Appearance),
                Command::PieceSet(set) => {
                    self.piece_set = set;
                    self.events.push(Event::SettingsChanged);
                }
                Command::BoardStyle(style) => {
                    self.board_style = style;
                    self.events.push(Event::SettingsChanged);
                }
                Command::Undo => {
                    self.undo();
                }
                Command::FlipBoard => {
                    self.flipped = !self.flipped;
                    self.events.push(Event::SettingsChanged);
                }
                Command::PlayAs(color) => {
                    self.player = color;
                    self.flipped = color == Color::Black;
                    self.events.push(Event::SettingsChanged);
                    let seed = self.rng.next_u64();
                    self.new_game(seed);
                }
                Command::Sound => {
                    self.sound = !self.sound;
                    self.events.push(Event::SettingsChanged);
                }
                Command::HelpTopics => self.overlay = Some(Overlay::Help),
                Command::About => self.overlay = Some(Overlay::About),
                Command::NewGame => {
                    // Back to playing the computer, then the host seeds it.
                    if self.versus_human {
                        self.versus_human = false;
                        self.events.push(Event::SettingsChanged);
                    }
                    return false;
                }
                Command::Exit => return false,
            }
            true
        }

        fn status_message(&self) -> String {
            if let Some(loser) = self.resigned {
                return match (self.versus_human, loser) {
                    (true, Color::White) => "White resigned: Black wins.".to_string(),
                    (true, Color::Black) => "Black resigned: White wins.".to_string(),
                    (false, _) => "You resigned: Chess Titans wins.".to_string(),
                };
            }
            let outcome = self.game.outcome();
            if outcome.is_over() {
                return match outcome {
                    Outcome::Checkmate { winner } if winner == self.player => {
                        "Checkmate: you win!".to_string()
                    }
                    Outcome::Checkmate { .. } => "Checkmate: Chess Titans wins.".to_string(),
                    _ => format!("{}.", outcome.describe()),
                };
            }
            if self.pending_ai {
                return format!("Chess Titans ({}) is thinking...", self.level.label());
            }
            if self.versus_human && self.selected.is_none() {
                return match self.game.turn() {
                    Color::White => "White to move.".to_string(),
                    Color::Black => "Black to move.".to_string(),
                };
            }
            if self.game.in_check() {
                return "Check! Your move.".to_string();
            }
            match self.selected.and_then(|sq| self.game.position().piece_at(sq)) {
                Some(piece) => {
                    let name = match piece.kind {
                        PieceKind::Pawn => "pawn",
                        PieceKind::Knight => "knight",
                        PieceKind::Bishop => "bishop",
                        PieceKind::Rook => "rook",
                        PieceKind::Queen => "queen",
                        PieceKind::King => "king",
                    };
                    format!("Choose a square for the {name}.")
                }
                None => "Your move: click a piece, then its square.".to_string(),
            }
        }

        fn square_at(&self, x: i32, y: i32) -> Option<Square> {
            let col = (x - BOARD.x - 8).div_euclid(SQUARE);
            let row = (y - BOARD.y - 8).div_euclid(SQUARE);
            if !(0..8).contains(&col) || !(0..8).contains(&row) {
                return None;
            }
            // The rim clicks land on no square.
            if !Rect::new(BOARD.x + 8, BOARD.y + 8, 8 * SQUARE, 8 * SQUARE).contains(x, y) {
                return None;
            }
            let (file, rank) = if self.flipped { (7 - col, row) } else { (col, 7 - row) };
            super::square(file, rank)
        }

        /// A click on the board: select, move, promote, or put the piece
        /// back down.
        fn board_click(&mut self, x: i32, y: i32) {
            let mover = if self.versus_human { self.game.turn() } else { self.player };
            if self.pending_ai
                || self.resigned.is_some()
                || self.game.outcome().is_over()
                || self.game.turn() != mover
            {
                return;
            }
            let Some(sq) = self.square_at(x, y) else {
                self.selected = None;
                self.targets.clear();
                return;
            };
            if self.selected.is_some() {
                let chosen: Vec<Move> = self.targets.iter().copied().filter(|mv| mv.to == sq).collect();
                if chosen.len() > 1 {
                    // The four promotions share a square: ask which piece.
                    self.overlay = Some(Overlay::Promotion { from: chosen[0].from, to: sq });
                    return;
                }
                if let Some(mv) = chosen.first().copied() {
                    self.play(mv);
                    if !self.versus_human && !self.game.outcome().is_over() {
                        self.pending_ai = true;
                    }
                    return;
                }
            }
            match self.game.position().piece_at(sq) {
                Some(piece) if piece.color == mover && self.selected != Some(sq) => {
                    self.selected = Some(sq);
                    self.targets = self.game.legal_moves_from(sq);
                    self.cue(Cue::Select);
                }
                _ => {
                    if self.selected.take().is_some() {
                        self.cue(Cue::Refused);
                    }
                    self.targets.clear();
                }
            }
        }

        fn overlay_lines(&self, overlay: Overlay) -> (String, Vec<String>) {
            match overlay {
                Overlay::Help => (
                    "How to play Chess Titans".to_string(),
                    vec![
                        "You play White against the computer; the Game menu".into(),
                        "changes the difficulty, your colour, and the board's".into(),
                        "way up. Click a piece to see where it may go, then".into(),
                        "click its square. Castling is the king's two-square".into(),
                        "move; a pawn reaching the far rank promotes to the".into(),
                        "piece you pick.".into(),
                        "".into(),
                        "Checkmate wins. Stalemate, threefold repetition, the".into(),
                        "fifty-move rule and bare material draw. Easy blunders".into(),
                        "like a beginner; Hard looks four moves deep.".into(),
                        "".into(),
                        "F2 new game, Ctrl+Z takes back a round of moves.".into(),
                    ],
                ),
                Overlay::About => (
                    "About Chess Titans".to_string(),
                    vec![
                        "Chess Titans for Bevel Frutivia.".into(),
                        "Recreated natively: our own engine, board, pieces".into(),
                        "and sounds, drawn and synthesized by code.".into(),
                        "No Microsoft code or assets are used.".into(),
                        "".into(),
                        format!(
                            "Played {}: won {}, lost {}, drawn {}.",
                            self.stats.played, self.stats.won, self.stats.lost, self.stats.drawn
                        ),
                    ],
                ),
                Overlay::Statistics => {
                    let s = &self.stats;
                    let mut lines = vec![
                        format!("Played {}: won {}, lost {}, drawn {}", s.played, s.won, s.lost, s.drawn),
                        String::new(),
                    ];
                    for (index, (played, won, lost, drawn)) in s.per_level.iter().enumerate() {
                        if *played > 0 {
                            lines.push(format!(
                                "Level {}: played {played}, won {won}, lost {lost}, drawn {drawn}",
                                index + 1
                            ));
                        }
                    }
                    if lines.len() == 2 {
                        lines.push("No games recorded yet.".into());
                    }
                    ("Statistics".to_string(), lines)
                }
                Overlay::Options => (
                    "Options".to_string(),
                    vec![
                        format!("Difficulty: {} (Game menu)", self.level.label()),
                        format!(
                            "Opponent: {}",
                            if self.versus_human { "human (F3)" } else { "computer (F2)" }
                        ),
                        format!("Sound: {}", if self.sound { "on" } else { "off" }),
                        "Ctrl+Z undo, Resign in the Game menu.".into(),
                    ],
                ),
                Overlay::Appearance => (
                    "Change Appearance".to_string(),
                    vec![
                        format!("Pieces: {} (Game menu)", self.piece_set.name()),
                        format!("Board: {} (Game menu)", self.board_style.name()),
                        "Porcelain, Frosted Glass, Wood, Black & Gold pieces;".into(),
                        "Porcelain, Marble and Wood boards.".into(),
                    ],
                ),
                Overlay::Finished => {
                    let outcome = self.game.outcome();
                    let title = if self.resigned.is_some() {
                        "Resigned"
                    } else {
                        match outcome {
                            Outcome::Checkmate { winner } if winner == self.player => "You win!",
                            Outcome::Checkmate { .. } => "Chess Titans wins",
                            _ => "Draw",
                        }
                    };
                    (
                        title.to_string(),
                        vec![
                            if self.resigned.is_some() {
                                self.status_message()
                            } else {
                                format!("{}.", outcome.describe())
                            },
                            format!("{} moves at {}.", (self.game.plies() + 1) / 2, self.level.label()),
                            "Press F2 for a new game, Ctrl+Z to take it back.".into(),
                        ],
                    )
                }
                Overlay::Promotion { .. } => ("Promote to:".to_string(), Vec::new()),
            }
        }

        fn paint_overlay(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, overlay: Overlay) {
            let c = &theme.colors;
            if let Overlay::Promotion { .. } = overlay {
                let w = 4 * 56 + 16;
                let h = 92;
                let box_rect = Rect::new((SIZE.0 - w) / 2, (SIZE.1 - h) / 2, w, h);
                fb.fill(box_rect, c.face);
                fb.frame(box_rect, c.highlight, c.dark_shadow);
                fb.frame(box_rect.inset(1, 1, 1, 1), c.light, c.shadow);
                fonts.bold.draw(fb, box_rect.x + 12, box_rect.y + 8, "Promote to:", c.text);
                for (rect, kind) in promotion_rects().into_iter().zip(PROMOTIONS) {
                    fb.fill(rect, LIGHT_SQUARE);
                    fb.frame(rect, RIM_EDGE, RIM_EDGE);
                    draw_piece(fb, Piece::new(self.player, kind), rect.x + 2, rect.y + 2, 2);
                }
                return;
            }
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

        fn paint_board(&self, fb: &mut Framebuffer, fonts: &Fonts) {
            let (light_square, dark_square, rim) = self.board_style.colors();
            fb.fill(BOARD, rim);
            fb.frame(BOARD, RIM_EDGE, RIM_EDGE);
            let position = self.game.position();
            let last = self.moves.last().copied();
            let checked_king = if self.game.in_check() {
                position.king_square(position.turn)
            } else {
                None
            };
            for sq in 0..64u8 {
                let rect = square_rect(sq, self.flipped);
                let light = (file_of(sq) + rank_of(sq)) % 2 == 1;
                let mut color = if light { light_square } else { dark_square };
                if last.is_some_and(|mv| mv.from == sq || mv.to == sq) {
                    color = mix(color, GOLD, 45);
                }
                if self.selected == Some(sq) {
                    color = mix(color, GOLD, 65);
                }
                if checked_king == Some(sq) {
                    color = mix(color, ALARM, 55);
                }
                fb.fill(rect, color);
                // Coordinates in the corners, the other square colour.
                let ink = if light { dark_square } else { light_square };
                let (col, row) = ((rect.x - BOARD.x - 8) / SQUARE, (rect.y - BOARD.y - 8) / SQUARE);
                if col == 0 {
                    let rank = (b'1' + sq / 8) as char;
                    fonts.regular.draw(fb, rect.x + 2, rect.y + 1, &rank.to_string(), ink);
                }
                if row == 7 {
                    let file = (b'a' + sq % 8) as char;
                    fonts.regular.draw(fb, rect.right() - 8, rect.bottom() - 13, &file.to_string(), ink);
                }
            }
            // Where the selected piece may go: a dot, or a ring round a
            // piece it may take.
            let mut shown: Vec<Square> = Vec::new();
            for mv in &self.targets {
                if shown.contains(&mv.to) {
                    continue;
                }
                shown.push(mv.to);
                let rect = square_rect(mv.to, self.flipped);
                let (cx, cy) = (rect.x + SQUARE / 2, rect.y + SQUARE / 2);
                if position.piece_at(mv.to).is_some() || position.is_capture(*mv) {
                    ring(fb, cx, cy, 23, TARGET);
                } else {
                    disc(fb, cx, cy, 6, TARGET);
                }
            }
            for sq in 0..64u8 {
                if let Some(piece) = position.piece_at(sq) {
                    let rect = square_rect(sq, self.flipped);
                    draw_piece_set(fb, piece, rect.x + 2, rect.y + 2, 2, self.piece_set);
                }
            }
        }

        fn paint_panel(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
            let c = &theme.colors;
            fb.fill(PANEL, c.face);
            fb.frame(PANEL, c.shadow, c.highlight);
            fb.frame(PANEL.inset(1, 1, 1, 1), c.dark_shadow, c.light);
            let x = PANEL.x + 10;
            let opponent = self.player.opposite();
            // The opponent's captures on top, the player's at the bottom,
            // the moves between: what each side has taken, as the pieces
            // themselves.
            let tray = |fb: &mut Framebuffer, by: Color, y: i32| {
                let label = format!("{} captured", by.name());
                fonts.bold.draw(fb, x, y, &label, c.text);
                let balance = self.game.material_balance();
                let ahead = if by == Color::White { balance } else { -balance };
                if ahead > 0 {
                    let text = format!("+{}.{}", ahead / 100, (ahead % 100) / 10);
                    let tx = PANEL.right() - 10 - fonts.bold.measure(&text);
                    fonts.bold.draw(fb, tx, y, &text, c.text);
                }
                for (i, kind) in self.game.captured_by(by).into_iter().enumerate() {
                    let px = x + (i % 8) as i32 * 20;
                    let py = y + 15 + (i / 8) as i32 * 22;
                    draw_piece_set(fb, Piece::new(by.opposite(), kind), px, py, 1, self.piece_set);
                }
            };
            tray(fb, opponent, PANEL.y + 8);
            fonts.bold.draw(fb, x, PANEL.y + 76, "Moves", c.text);
            let history = self.game.san_history();
            let rows = history.len().div_ceil(2);
            let first = rows.saturating_sub(18);
            for row in first..rows {
                let y = PANEL.y + 92 + (row - first) as i32 * 14;
                let white = &history[row * 2];
                let black = history.get(row * 2 + 1).map_or("", String::as_str);
                let text = format!("{}. {} {}", row + 1, white, black);
                let font = if row + 1 == rows { fonts.bold } else { fonts.regular };
                font.draw(fb, x, y, &text, c.text);
            }
            tray(fb, self.player, PANEL.y + 352);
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

    impl Form for ChessWindow {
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
            self.paint_board(fb, fonts);
            self.paint_panel(fb, theme, fonts);
            // The status line: the message, then the match at the right.
            let c = &theme.colors;
            let status = Rect::new(BOARD.x, BOARD.bottom(), PANEL.right() - BOARD.x, STATUS_H);
            fb.fill(status, c.face);
            fb.hline(status.x, status.y, status.w, c.shadow);
            fonts.regular.draw(fb, status.x + 4, status.y + 3, &self.status_message(), c.text);
            let counters = format!("{} - you play {}", self.difficulty.name(), self.player.name());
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
                Part::Board => Some(Rect::new(
                    window::FRAME,
                    window::CLIENT_Y_WITH_MENU,
                    SIZE.0 - 2 * window::FRAME,
                    BOARD.h + STATUS_H,
                )),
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
                    self.targets.clear();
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
            if let Some(overlay) = self.overlay {
                match overlay {
                    Overlay::Promotion { from, to } => {
                        self.overlay = None;
                        if let Some(i) = promotion_rects().iter().position(|r| r.contains(x, y)) {
                            let mv = Move::promoting(from, to, PROMOTIONS[i]);
                            self.play(mv);
                            if !self.versus_human && !self.game.outcome().is_over() {
                                self.pending_ai = true;
                            }
                        }
                    }
                    _ => self.overlay = None,
                }
                return Press::Done;
            }
            match part {
                Some(Part::Board) => {
                    self.board_click(x, y);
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

        fn window() -> ChessWindow {
            ChessWindow::new(Era::Win98, 42, Statistics::default(), true)
        }

        fn fonts() -> (Font, Font) {
            (
                Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap(),
                Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap(),
            )
        }

        fn click(form: &mut ChessWindow, sq: &str) {
            let rect = square_rect(super::super::parse_square(sq).unwrap(), form.flipped);
            let mut input = Controller::default();
            input.mouse_down(form, rect.x + SQUARE / 2, rect.y + SQUARE / 2);
            input.mouse_up(form, rect.x + SQUARE / 2, rect.y + SQUARE / 2);
        }

        #[test]
        fn click_click_moves_and_the_engine_answers_on_the_tick() {
            let mut form = window();
            click(&mut form, "e2");
            assert_eq!(form.selected, super::super::parse_square("e2"));
            assert_eq!(form.targets.len(), 2, "e3 and e4");
            click(&mut form, "e4");
            assert_eq!(form.game.san_history(), ["e4"]);
            assert!(form.ai_pending(), "the engine waits for its tick");
            assert!(form.tick_ai());
            assert_eq!(form.game.plies(), 2);
            assert_eq!(form.game.turn(), Color::White);
            assert!(!form.ai_pending());
            // Undo takes back the round, not one ply.
            assert!(form.undo());
            assert_eq!(form.game.plies(), 0);
            assert_eq!(form.game.turn(), Color::White);
            // An illegal destination puts the piece back down.
            click(&mut form, "e2");
            click(&mut form, "e5");
            assert_eq!(form.selected, None);
            assert_eq!(form.game.plies(), 0);
        }

        #[test]
        fn promotion_asks_which_piece() {
            let mut form = window();
            form.game = Game::from_fen("8/P6p/8/8/8/8/k6K/8 w - - 0 1").unwrap();
            click(&mut form, "a7");
            click(&mut form, "a8");
            assert!(matches!(form.overlay, Some(Overlay::Promotion { .. })));
            assert_eq!(form.game.plies(), 0, "nothing is played until the pick");
            // Pick the knight (the second box).
            let rect = promotion_rects()[1];
            let mut input = Controller::default();
            input.mouse_down(&mut form, rect.x + 26, rect.y + 26);
            input.mouse_up(&mut form, rect.x + 26, rect.y + 26);
            assert_eq!(form.game.san_history(), ["a8=N"]);
            assert!(form.ai_pending());
        }

        #[test]
        fn playing_black_flips_the_board_and_the_engine_opens() {
            let mut form = window();
            assert!(form.command(Command::PlayAs(Color::Black)));
            assert!(form.flipped);
            assert!(form.ai_pending());
            assert!(form.tick_ai());
            assert_eq!(form.game.plies(), 1);
            assert_eq!(form.game.turn(), Color::Black);
            // Flip alone changes nothing but the way up.
            assert!(form.command(Command::FlipBoard));
            assert!(!form.flipped);
            assert_eq!(form.game.plies(), 1);
        }

        #[test]
        fn settings_round_trip_and_a_finished_game_is_recorded_once() {
            let mut form = window();
            form.difficulty = Difficulty::Hard;
            form.sound = false;
            form.stats = Statistics { played: 3, won: 1, lost: 1, drawn: 1, ..Statistics::default() };
            let text = form.settings_merged_into("# mine\r\nnote = keep me\r\nplayed = 99\r\n");
            assert!(text.contains("note = keep me\r\n"), "{text}");
            assert!(text.contains("played = 3\r\n"), "{text}");
            let mut other = window();
            other.apply_settings(&text);
            assert_eq!(other.stats, form.stats);
            assert_eq!(other.difficulty, Difficulty::Hard);
            assert!(!other.sound);
            // Mate in one, played by hand: recorded, celebrated, and undo
            // writes it back out of the statistics.
            let mut form = window();
            form.game =
                Game::from_fen("r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 0 1").unwrap();
            click(&mut form, "h5");
            click(&mut form, "f7");
            assert_eq!(form.game.outcome(), Outcome::Checkmate { winner: Color::White });
            assert_eq!(form.stats.played, 1);
            assert_eq!(form.stats.won, 1);
            assert_eq!(form.stats.per_level[4], (1, 1, 0, 0), "recorded at level 5");
            assert!(matches!(form.overlay, Some(Overlay::Finished)));
            assert!(!form.ai_pending());
            assert!(form.undo());
            assert_eq!(form.stats, Statistics::default());
            assert_eq!(form.game.outcome(), Outcome::Ongoing);
        }

        #[test]
        fn versus_human_and_resign() {
            let mut form = window();
            assert!(form.command(Command::NewGameHuman));
            assert!(form.versus_human);
            click(&mut form, "e2");
            click(&mut form, "e4");
            assert!(!form.ai_pending());
            // Black is a person too now.
            click(&mut form, "e7");
            click(&mut form, "e5");
            assert_eq!(form.game.plies(), 2);
            assert!(form.undo());
            assert_eq!(form.game.plies(), 1, "human undo takes one ply");
            assert!(form.command(Command::Resign));
            assert_eq!(form.resigned, Some(Color::Black));
            assert_eq!(form.stats.played, 0, "human games are not recorded");
            // Against the computer, resigning records a loss at the level.
            let mut form = window();
            form.level = Level(8);
            assert!(form.command(Command::Resign));
            assert_eq!(form.stats.lost, 1);
            assert_eq!(form.stats.per_level[7], (1, 0, 1, 0));
            assert!(!form.resign(), "once only");
        }

        #[test]
        fn the_window_paints_and_the_menus_line_up() {
            let (regular, bold) = fonts();
            let fonts = Fonts { regular: &regular, bold: &bold };
            let mut form = window();
            form.layout(&fonts);
            let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0);
            form.paint(&mut fb, theme::theme(Era::Win98), &fonts);
            assert_eq!(fb.get(BOARD.x + 2, BOARD.y + 2), RIM);
            // a1 is a dark square, h1 light, from White's chair.
            let a1 = square_rect(0, false);
            assert_eq!(fb.get(a1.x + 1, a1.y + 1), DARK_SQUARE);
            let h1 = square_rect(7, false);
            assert_eq!(fb.get(h1.x + 1, h1.y + 1), LIGHT_SQUARE);
            assert_eq!(form.menu(0).entries.len(), GAME_MENU.len());
            assert_eq!(command_at(0, 0), Some(Command::NewGame));
            assert_eq!(command_at(0, 1), Some(Command::NewGameHuman));
            assert_eq!(command_at(0, 3), Some(Command::Difficulty(Difficulty::Easy)));
            assert_eq!(command_at(1, 2), Some(Command::About));
            for size in [16, 32] {
                let icon = program_icon(size);
                assert_eq!((icon.width, icon.height), (size, size));
                assert!(icon.pixels.iter().any(|&p| p >> 24 != 0));
            }
            // At most sixteen colours in the 32x32 icon.
            let icon = program_icon(32);
            let mut colors: Vec<u32> = icon.pixels.clone();
            colors.sort_unstable();
            colors.dedup();
            assert!(colors.len() <= 16, "{} colours", colors.len());
            for cue in [Cue::Select, Cue::Move, Cue::Capture, Cue::Check, Cue::Refused, Cue::Win, Cue::Lose, Cue::Draw] {
                assert_eq!(&cue.wave()[..4], b"RIFF");
            }
            // Every piece mask is a full 24x24 of body, detail and air.
            for kind in PieceKind::ALL {
                for row in mask(kind) {
                    assert_eq!(row.len(), 24, "{kind:?}");
                    assert!(row.bytes().all(|b| matches!(b, b'#' | b'o' | b'.')));
                }
            }
        }
    }
}
