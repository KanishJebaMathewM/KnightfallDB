//! Bounded standard-chess replay and adjudication.

use std::{collections::HashMap, error::Error, fmt};

use cozy_chess::{Board, Color, Move, Piece, Rank, Square};

use crate::{MoveError, NormalizedMove, Position};

/// Default and maximum number of accepted plies in a game.
pub const MAX_GAME_PLIES: u16 = 256;

const AUTOMATIC_HALFMOVES: u16 = 150;
const AUTOMATIC_OCCURRENCES: u16 = 5;

/// Versioned game boundary policy. Identifiers are draft compatibility inputs.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TerminationProfile {
    /// Recognizes bare kings and one minor piece against a bare king as dead.
    #[default]
    ExperimentalV1,
}

impl TerminationProfile {
    pub const fn id(self) -> &'static str {
        match self {
            Self::ExperimentalV1 => "kf-experimental-termination-v1",
        }
    }
}

/// Whether the game may continue, ended under the chess policy, or hit the codec boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameOutcome {
    Ongoing,
    /// The side to move lost. The final position has no legal replies.
    Checkmate,
    Stalemate,
    ProvenDeadPosition,
    FivefoldRepetition,
    SeventyFiveMoveDraw,
    AdministrativePlyLimit,
}

/// A rejected move or invalid lifecycle configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameError {
    InvalidPlyLimit(u16),
    Terminated(GameOutcome),
    Move(MoveError),
    CounterOverflow,
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPlyLimit(limit) => {
                write!(f, "ply limit {limit} must be in 1..={MAX_GAME_PLIES}")
            }
            Self::Terminated(outcome) => write!(f, "game already terminated: {outcome:?}"),
            Self::Move(error) => error.fmt(f),
            Self::CounterOverflow => f.write_str("game counter overflow"),
        }
    }
}

impl Error for GameError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Move(error) => Some(error),
            _ => None,
        }
    }
}

/// Exact repetition identity for standard chess. Counters are excluded.
///
/// Black occupancy is implicitly the occupied squares outside white occupancy.
/// This representation is opaque and has no persisted encoding.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct PositionIdentity {
    pieces: [u64; 6],
    white: u64,
    side_and_rights: u8,
    legal_en_passant: Option<u8>,
}

impl Position {
    /// Returns the exact position key used for repetition adjudication.
    pub fn repetition_identity(&self) -> PositionIdentity {
        let board = &self.0;
        let mut side_and_rights = u8::from(board.side_to_move() == Color::Black);
        for (color, offset) in [(Color::White, 1), (Color::Black, 3)] {
            let rights = board.castle_rights(color);
            side_and_rights |= u8::from(rights.short.is_some()) << offset;
            side_and_rights |= u8::from(rights.long.is_some()) << (offset + 1);
        }
        PositionIdentity {
            pieces: Piece::ALL.map(|piece| board.pieces(piece).0),
            white: board.colors(Color::White).0,
            side_and_rights,
            legal_en_passant: legal_en_passant(board).map(|square| square as u8),
        }
    }
}

fn legal_en_passant(board: &Board) -> Option<Square> {
    let file = board.en_passant()?;
    let side = board.side_to_move();
    let from_rank = Rank::Fifth.relative_to(side);
    let to = Square::new(file, Rank::Sixth.relative_to(side));
    let pawns = board.pieces(Piece::Pawn) & board.colors(side);
    for from in pawns {
        if from.rank() == from_rank
            && (from.file() as u8).abs_diff(file as u8) == 1
            && board.is_legal(Move {
                from,
                to,
                promotion: None,
            })
        {
            return Some(to);
        }
    }
    None
}

/// A bounded game starting from the standard initial position.
///
/// Position-level legal moves remain available for inspection after termination.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Game {
    position: Position,
    history: Vec<NormalizedMove>,
    plies: u16,
    halfmove_clock: u16,
    occurrences: HashMap<PositionIdentity, u16>,
    profile: TerminationProfile,
    outcome: GameOutcome,
    ply_limit: u16,
}

impl Default for Game {
    fn default() -> Self {
        Self::new(TerminationProfile::default(), MAX_GAME_PLIES).expect("valid default limit")
    }
}

impl Game {
    /// Creates a standard game with an administrative limit in 1..=256.
    pub fn new(profile: TerminationProfile, ply_limit: u16) -> Result<Self, GameError> {
        if !(1..=MAX_GAME_PLIES).contains(&ply_limit) {
            return Err(GameError::InvalidPlyLimit(ply_limit));
        }
        let mut game = Self {
            position: Position::initial(),
            history: Vec::new(),
            plies: 0,
            halfmove_clock: 0,
            occurrences: HashMap::new(),
            profile,
            outcome: GameOutcome::Ongoing,
            ply_limit,
        };
        game.occurrences
            .insert(game.position.repetition_identity(), 1);
        Ok(game)
    }

    /// Resets to the standard setup, retaining the configured profile and limit.
    pub fn reset(&mut self) {
        self.position = Position::initial();
        self.history.clear();
        self.plies = 0;
        self.halfmove_clock = 0;
        self.occurrences.clear();
        self.occurrences
            .insert(self.position.repetition_identity(), 1);
        self.outcome = GameOutcome::Ongoing;
    }

    pub const fn position(&self) -> &Position {
        &self.position
    }

    pub fn history(&self) -> &[NormalizedMove] {
        &self.history
    }

    pub const fn plies(&self) -> u16 {
        self.plies
    }

    pub const fn halfmove_clock(&self) -> u16 {
        self.halfmove_clock
    }

    /// Counts occurrences of the current identity, including the current position.
    pub fn repetitions(&self) -> u16 {
        self.occurrences[&self.position.repetition_identity()]
    }

    pub const fn profile(&self) -> TerminationProfile {
        self.profile
    }

    pub const fn outcome(&self) -> GameOutcome {
        self.outcome
    }

    pub const fn ply_limit(&self) -> u16 {
        self.ply_limit
    }

    /// Plays a canonical move and returns the resulting outcome. Errors preserve state.
    pub fn play(&mut self, mv: NormalizedMove) -> Result<GameOutcome, GameError> {
        if self.outcome != GameOutcome::Ongoing {
            return Err(GameError::Terminated(self.outcome));
        }

        let mut next = self.position.clone();
        next.play(mv).map_err(GameError::Move)?;

        let board = &self.position.0;
        let from = Square::index(usize::from(mv.from));
        let to = Square::index(usize::from(mv.to));
        let resets_clock = board.piece_on(from) == Some(Piece::Pawn)
            || board.colors(!board.side_to_move()).has(to);
        let halfmove_clock = if resets_clock {
            0
        } else {
            self.halfmove_clock
                .checked_add(1)
                .ok_or(GameError::CounterOverflow)?
        };
        let plies = self
            .plies
            .checked_add(1)
            .ok_or(GameError::CounterOverflow)?;

        let key = next.repetition_identity();
        let repetitions = self
            .occurrences
            .get(&key)
            .copied()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(GameError::CounterOverflow)?;
        let outcome = self.adjudicate(&next, plies, halfmove_clock, repetitions);

        self.occurrences.insert(key, repetitions);
        self.position = next;
        self.history.push(mv);
        self.plies = plies;
        self.halfmove_clock = halfmove_clock;
        self.outcome = outcome;
        Ok(outcome)
    }

    fn adjudicate(
        &self,
        position: &Position,
        plies: u16,
        halfmove_clock: u16,
        repetitions: u16,
    ) -> GameOutcome {
        let board = &position.0;
        if !board.generate_moves(|_| true) {
            if board.checkers().is_empty() {
                GameOutcome::Stalemate
            } else {
                GameOutcome::Checkmate
            }
        } else if self.profile.proves_dead(board) {
            GameOutcome::ProvenDeadPosition
        } else if repetitions >= AUTOMATIC_OCCURRENCES {
            GameOutcome::FivefoldRepetition
        } else if halfmove_clock >= AUTOMATIC_HALFMOVES {
            GameOutcome::SeventyFiveMoveDraw
        } else if plies >= self.ply_limit {
            GameOutcome::AdministrativePlyLimit
        } else {
            GameOutcome::Ongoing
        }
    }
}

impl TerminationProfile {
    fn proves_dead(self, board: &Board) -> bool {
        match self {
            Self::ExperimentalV1 => match board.occupied().len() {
                2 => true,
                3 => !(board.pieces(Piece::Bishop) | board.pieces(Piece::Knight)).is_empty(),
                _ => false,
            },
        }
    }
}

#[cfg(test)]
mod tests;
