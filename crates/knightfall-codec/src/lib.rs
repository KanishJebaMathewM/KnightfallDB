//! Draft codec 1/1. Reversible, bounded in-memory encoding into canonical chess moves.

use std::{error::Error, fmt, mem::size_of};

use knightfall_chess::{Game, GameError, GameOutcome, MoveError, TerminationProfile};

pub use knightfall_chess::NormalizedMove;

mod bits;
mod frame;

pub use frame::{
    CodecContext, FrameError, decode_binary, encode_binary, pack_move_word, parse_frame,
    serialize_frame, unpack_move_word,
};

use bits::{Reader, Writer, bit_len};

pub const CODEC_ID: u16 = 1;
pub const CODEC_REVISION: u16 = 1;
pub const TERMINATION_PROFILE: &str = TerminationProfile::ExperimentalV1.id();
pub const GAME_PLY_LIMIT: u16 = 256;

/// A draft in-memory chunk. Call [`decode_chunk`] to validate externally supplied games.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EncodedChunk {
    pub codec_id: u16,
    pub revision: u16,
    pub termination_profile: String,
    pub payload_len: usize,
    pub games: Vec<Vec<NormalizedMove>>,
}

/// Operational limits independent of the codec identity and fixed game boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CodecLimits {
    pub max_input_bytes: usize,
    pub max_output_bytes: usize,
    pub max_games: usize,
    pub max_moves: usize,
    /// Maximum input or serialized binary frame bytes.
    pub max_frame_bytes: usize,
    /// Operational framing cap, subject to the fixed codec maximum of 256 plies.
    pub max_plies_per_game: usize,
    /// Logical game-vector headers plus move elements, using their native Rust sizes.
    pub max_encoded_bytes: usize,
    /// Maximum number of replay plies, including forced moves.
    pub max_decode_work: usize,
}

impl Default for CodecLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: 1024 * 1024,
            max_output_bytes: 1024 * 1024,
            max_games: 256 * 1024,
            max_moves: 4 * 1024 * 1024,
            max_frame_bytes: 16 * 1024 * 1024,
            max_plies_per_game: usize::from(GAME_PLY_LIMIT),
            max_encoded_bytes: 32 * 1024 * 1024,
            max_decode_work: 4 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Resource {
    InputBytes,
    OutputBytes,
    Games,
    Moves,
    EncodedBytes,
    FrameBytes,
    PliesPerGame,
    DecodeWork,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CodecError {
    UnsupportedCodec(u16),
    UnsupportedRevision(u16),
    UnsupportedProfile,
    InvalidMove(MoveError),
    InvalidRank { rank: usize, capacity: usize },
    InvalidPadding,
    Truncated,
    TrailingData,
    InvalidGameBoundary,
    TerminalGame(GameOutcome),
    ArithmeticOverflow,
    LimitExceeded(Resource),
    PayloadLengthMismatch,
    AllocationFailed,
    InternalInvariant,
    Chess(GameError),
    Frame(FrameError),
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedCodec(id) => write!(f, "unsupported codec ID {id}"),
            Self::UnsupportedRevision(revision) => {
                write!(f, "unsupported codec revision {revision}")
            }
            Self::UnsupportedProfile => f.write_str("unsupported termination profile"),
            Self::InvalidMove(error) => error.fmt(f),
            Self::InvalidRank { rank, capacity } => {
                write!(f, "rank {rank} cannot encode {capacity} bits")
            }
            Self::InvalidPadding => f.write_str("nonzero final rank padding"),
            Self::Truncated => f.write_str("chess moves ended before payload recovery"),
            Self::TrailingData => f.write_str("chess moves or games follow payload completion"),
            Self::InvalidGameBoundary => f.write_str("empty game or reset before termination"),
            Self::TerminalGame(outcome) => write!(f, "move follows terminal outcome {outcome:?}"),
            Self::ArithmeticOverflow => f.write_str("codec size arithmetic overflow"),
            Self::LimitExceeded(resource) => {
                write!(f, "codec resource limit exceeded for {resource:?}")
            }
            Self::PayloadLengthMismatch => {
                f.write_str("declared payload cannot fit in supplied moves")
            }
            Self::AllocationFailed => f.write_str("codec buffer allocation failed"),
            Self::InternalInvariant => f.write_str("codec invariant violated"),
            Self::Chess(error) => error.fmt(f),
            Self::Frame(error) => error.fmt(f),
        }
    }
}

impl Error for CodecError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidMove(error) => Some(error),
            Self::Chess(error) => Some(error),
            Self::Frame(error) => Some(error),
            _ => None,
        }
    }
}

impl From<MoveError> for CodecError {
    fn from(error: MoveError) -> Self {
        Self::InvalidMove(error)
    }
}

impl From<GameError> for CodecError {
    fn from(error: GameError) -> Self {
        Self::Chess(error)
    }
}

fn limit(value: usize, max: usize, resource: Resource) -> Result<(), CodecError> {
    if value > max {
        Err(CodecError::LimitExceeded(resource))
    } else {
        Ok(())
    }
}

fn add(left: usize, right: usize) -> Result<usize, CodecError> {
    left.checked_add(right)
        .ok_or(CodecError::ArithmeticOverflow)
}

fn multiply(left: usize, right: usize) -> Result<usize, CodecError> {
    left.checked_mul(right)
        .ok_or(CodecError::ArithmeticOverflow)
}

fn check_size(games: usize, moves: usize, limits: &CodecLimits) -> Result<(), CodecError> {
    limit(games, limits.max_games, Resource::Games)?;
    limit(moves, limits.max_moves, Resource::Moves)?;
    let headers = multiply(games, size_of::<Vec<NormalizedMove>>())?;
    let elements = multiply(moves, size_of::<NormalizedMove>())?;
    limit(
        add(headers, elements)?,
        limits.max_encoded_bytes,
        Resource::EncodedBytes,
    )
}

fn new_game() -> Result<Game, CodecError> {
    Ok(Game::new(
        TerminationProfile::ExperimentalV1,
        GAME_PLY_LIMIT,
    )?)
}

fn capacity(move_count: usize) -> Result<usize, CodecError> {
    let width = move_count
        .checked_ilog2()
        .ok_or(CodecError::InternalInvariant)? as usize;
    if width > bits::MAX_RANK_BITS {
        return Err(CodecError::InternalInvariant);
    }
    Ok(width)
}

fn check_rank(rank: usize, capacity: usize) -> Result<(), CodecError> {
    if rank >= 1usize << capacity {
        Err(CodecError::InvalidRank { rank, capacity })
    } else {
        Ok(())
    }
}

/// Encodes bytes under draft codec 1/1 using standard games and canonical move ranks.
pub fn encode_chunk(input: &[u8], limits: &CodecLimits) -> Result<EncodedChunk, CodecError> {
    let mut games = Vec::new();
    encode_games(input, limits, |history, _| {
        let mut moves = Vec::new();
        moves
            .try_reserve_exact(history.len())
            .map_err(|_| CodecError::AllocationFailed)?;
        moves.extend_from_slice(history);
        games
            .try_reserve(1)
            .map_err(|_| CodecError::AllocationFailed)?;
        games.push(moves);
        Ok(())
    })?;
    Ok(EncodedChunk {
        codec_id: CODEC_ID,
        revision: CODEC_REVISION,
        termination_profile: TERMINATION_PROFILE.into(),
        payload_len: input.len(),
        games,
    })
}

fn encode_games(
    input: &[u8],
    limits: &CodecLimits,
    mut on_game: impl FnMut(&[NormalizedMove], usize) -> Result<(), CodecError>,
) -> Result<usize, CodecError> {
    limit(input.len(), limits.max_input_bytes, Resource::InputBytes)?;
    let mut reader = Reader::new(input)?;
    if reader.finished() {
        return Ok(0);
    }
    let mut game_count = 0;
    let mut total_moves = 0;
    let mut game = new_game()?;
    let mut choices = Vec::new();
    while !reader.finished() {
        game_count = add(game_count, 1)?;
        check_size(game_count, add(total_moves, 1)?, limits)?;
        while !reader.finished() && game.outcome() == GameOutcome::Ongoing {
            total_moves = add(total_moves, 1)?;
            check_size(game_count, total_moves, limits)?;
            game.position().legal_moves_into(&mut choices)?;
            let width = capacity(choices.len())?;
            let (rank, _) = reader.read(width)?;
            let mv = *choices.get(rank).ok_or(CodecError::InternalInvariant)?;
            game.play(mv)?;
        }
        on_game(game.history(), total_moves)?;
        if !reader.finished() {
            game.reset();
        }
    }
    Ok(game_count)
}

/// Replays and validates a chunk, returning bytes only after complete canonical recovery.
pub fn decode_chunk(chunk: &EncodedChunk, limits: &CodecLimits) -> Result<Vec<u8>, CodecError> {
    replay_chunk(chunk, limits, true)
}

fn replay_chunk(
    chunk: &EncodedChunk,
    limits: &CodecLimits,
    collect: bool,
) -> Result<Vec<u8>, CodecError> {
    CodecContext::from(chunk).validate(limits)?;
    check_size(chunk.games.len(), 0, limits)?;
    if chunk.payload_len == 0 {
        return if chunk.games.is_empty() {
            Ok(Vec::new())
        } else {
            Err(CodecError::TrailingData)
        };
    }
    bit_len(chunk.payload_len)?;
    let mut total_moves = 0;
    for moves in &chunk.games {
        if moves.is_empty() {
            return Err(CodecError::InvalidGameBoundary);
        }
        total_moves = add(total_moves, moves.len())?;
        check_size(chunk.games.len(), total_moves, limits)?;
        limit(total_moves, limits.max_decode_work, Resource::DecodeWork)?;
    }
    let mut replay = Replay::new(chunk.payload_len, total_moves, collect)?;
    for (index, moves) in chunk.games.iter().enumerate() {
        replay.play_game(
            moves.iter().copied().map(Ok),
            index + 1 == chunk.games.len(),
        )?;
    }
    replay.finish()
}

struct Replay {
    game: Game,
    choices: Vec<NormalizedMove>,
    writer: Writer,
}

impl Replay {
    fn new(payload_len: usize, moves: usize, collect: bool) -> Result<Self, CodecError> {
        if moves == 0 && payload_len != 0 {
            return Err(CodecError::Truncated);
        }
        // Each ply contributes at most 16 bits. Check before reserving output.
        if bit_len(payload_len)? > multiply(moves, bits::MAX_RANK_BITS)? {
            return Err(CodecError::PayloadLengthMismatch);
        }
        Ok(Self {
            game: new_game()?,
            choices: Vec::new(),
            writer: Writer::new(payload_len, collect)?,
        })
    }

    fn play_game(
        &mut self,
        moves: impl Iterator<Item = Result<NormalizedMove, CodecError>>,
        last: bool,
    ) -> Result<(), CodecError> {
        if self.writer.finished() {
            return Err(CodecError::TrailingData);
        }
        for mv in moves {
            let mv = mv?;
            if self.writer.finished() {
                return Err(CodecError::TrailingData);
            }
            let outcome = self.game.outcome();
            if outcome != GameOutcome::Ongoing {
                return Err(CodecError::TerminalGame(outcome));
            }
            self.game.position().legal_moves_into(&mut self.choices)?;
            let width = capacity(self.choices.len())?;
            let rank = self
                .choices
                .binary_search(&mv)
                .map_err(|_| MoveError::IllegalMove(mv))?;
            check_rank(rank, width)?;
            self.writer.write(rank, width)?;
            self.game.play(mv)?;
        }
        if !last && !self.writer.finished() {
            if self.game.outcome() == GameOutcome::Ongoing {
                return Err(CodecError::InvalidGameBoundary);
            }
            self.game.reset();
        }
        Ok(())
    }

    fn finish(self) -> Result<Vec<u8>, CodecError> {
        self.writer.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_ranges() {
        assert_eq!(capacity(0), Err(CodecError::InternalInvariant));
        for (count, width) in [(1, 0), (2, 1), (3, 1), (8, 3), (20, 4), (32, 5), (40, 5)] {
            assert_eq!(capacity(count), Ok(width));
            for rank in 0..=count {
                assert_eq!(check_rank(rank, width).is_ok(), rank < (1 << width));
            }
        }
    }
}
