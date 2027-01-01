//! Canonical legal moves for standard chess positions.
//!
//! A position starts from the standard setup and can advance only by legal moves.
//! Game-history and draw adjudication belong to a higher layer.

use std::{error::Error, fmt};

use cozy_chess::{Board, Move, Piece, Square};

mod game;

pub use game::{
    Game, GameError, GameOutcome, MAX_GAME_PLIES, PositionIdentity, TerminationProfile,
};

/// Numeric promotion codes used in canonical move ordering.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub enum Promotion {
    None = 0,
    Knight = 1,
    Bishop = 2,
    Rook = 3,
    Queen = 4,
}

/// A normalized move ordered by origin, destination and then promotion code.
///
/// Squares use a1 = 0 through h8 = 63. Castling uses the king's destination.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct NormalizedMove {
    from: u8,
    to: u8,
    promotion: Promotion,
}

impl NormalizedMove {
    /// Checks numeric fields. Use [`Position::validate_move`] to check legality.
    pub fn try_new(from: u8, to: u8, promotion: u8) -> Result<Self, MoveError> {
        if from >= 64 || to >= 64 {
            return Err(MoveError::InvalidSquare { from, to });
        }
        let promotion = match promotion {
            0 => Promotion::None,
            1 => Promotion::Knight,
            2 => Promotion::Bishop,
            3 => Promotion::Rook,
            4 => Promotion::Queen,
            code => return Err(MoveError::InvalidPromotion(code)),
        };
        Ok(Self {
            from,
            to,
            promotion,
        })
    }

    /// Returns the numeric fields in canonical sort order.
    pub const fn components(self) -> (u8, u8, u8) {
        (self.from, self.to, self.promotion as u8)
    }
}

/// A controlled failure at the legal move adapter boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MoveError {
    InvalidSquare { from: u8, to: u8 },
    InvalidPromotion(u8),
    IllegalMove(NormalizedMove),
    DuplicateMove(NormalizedMove),
    InvalidGeneratedPromotion,
}

impl fmt::Display for MoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSquare { from, to } => write!(f, "square out of range: {from} to {to}"),
            Self::InvalidPromotion(code) => write!(f, "invalid promotion code: {code}"),
            Self::IllegalMove(mv) => write!(f, "illegal move: {:?}", mv.components()),
            Self::DuplicateMove(mv) => {
                write!(f, "duplicate normalized move: {:?}", mv.components())
            }
            Self::InvalidGeneratedPromotion => {
                f.write_str("generator returned an invalid promotion")
            }
        }
    }
}

impl Error for MoveError {}

const CASTLES: [(Square, Square, Square); 4] = [
    (Square::E1, Square::G1, Square::H1),
    (Square::E1, Square::C1, Square::A1),
    (Square::E8, Square::G8, Square::H8),
    (Square::E8, Square::C8, Square::A8),
];

/// A standard-chess position accessed through canonical moves.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Position(Board);

impl Position {
    /// Returns the standard initial position.
    pub fn initial() -> Self {
        Self::default()
    }

    /// Generates and sorts the complete legal move set for the side to move.
    pub fn legal_moves(&self) -> Result<Vec<NormalizedMove>, MoveError> {
        let mut moves = Vec::new();
        let mut error = None;
        self.0.generate_moves(|group| {
            for mv in group {
                match self.normalize(mv) {
                    Ok(mv) => moves.push(mv),
                    Err(failure) => {
                        error = Some(failure);
                        return true;
                    }
                }
            }
            false
        });
        if let Some(error) = error {
            return Err(error);
        }
        sort_and_check_unique(&mut moves)?;
        Ok(moves)
    }

    /// Checks whether the move is legal in this position.
    pub fn validate_move(&self, mv: NormalizedMove) -> Result<(), MoveError> {
        if self.0.is_legal(self.to_library(mv)?) {
            Ok(())
        } else {
            Err(MoveError::IllegalMove(mv))
        }
    }

    /// Plays a legal move. On error the position is preserved.
    pub fn play(&mut self, mv: NormalizedMove) -> Result<(), MoveError> {
        let library_move = self.to_library(mv)?;
        self.0
            .try_play(library_move)
            .map_err(|_| MoveError::IllegalMove(mv))
    }

    fn normalize(&self, mv: Move) -> Result<NormalizedMove, MoveError> {
        let mut to = mv.to;
        if self.0.piece_on(mv.from) == Some(Piece::King) {
            for (from, king_to, rook_from) in CASTLES {
                if mv.from == from && mv.to == rook_from {
                    to = king_to;
                    break;
                }
            }
        }
        let promotion = match mv.promotion {
            None => Promotion::None,
            Some(Piece::Knight) => Promotion::Knight,
            Some(Piece::Bishop) => Promotion::Bishop,
            Some(Piece::Rook) => Promotion::Rook,
            Some(Piece::Queen) => Promotion::Queen,
            Some(Piece::Pawn | Piece::King) => return Err(MoveError::InvalidGeneratedPromotion),
        };
        Ok(NormalizedMove {
            from: mv.from as u8,
            to: to as u8,
            promotion,
        })
    }

    fn to_library(&self, mv: NormalizedMove) -> Result<Move, MoveError> {
        let from = Square::index(usize::from(mv.from));
        let mut to = Square::index(usize::from(mv.to));
        if self.0.piece_on(from) == Some(Piece::King) {
            for (king_from, king_to, rook_from) in CASTLES {
                if from == king_from {
                    if to == king_to {
                        to = rook_from;
                        break;
                    }
                    if to == rook_from {
                        return Err(MoveError::IllegalMove(mv));
                    }
                }
            }
        }
        let promotion = match mv.promotion {
            Promotion::None => None,
            Promotion::Knight => Some(Piece::Knight),
            Promotion::Bishop => Some(Piece::Bishop),
            Promotion::Rook => Some(Piece::Rook),
            Promotion::Queen => Some(Piece::Queen),
        };
        Ok(Move {
            from,
            to,
            promotion,
        })
    }
}

fn sort_and_check_unique(moves: &mut [NormalizedMove]) -> Result<(), MoveError> {
    moves.sort_unstable();
    if let Some(pair) = moves.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(MoveError::DuplicateMove(pair[0]));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
