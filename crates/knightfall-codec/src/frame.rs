//! Canonical game framing for draft codec 1/1.

use std::{error::Error, fmt};

use crate::{
    CODEC_ID, CODEC_REVISION, CodecError, CodecLimits, EncodedChunk, GAME_PLY_LIMIT,
    NormalizedMove, Replay, Resource, TERMINATION_PROFILE, add, check_size, encode_games, limit,
    multiply, replay_chunk,
};

const COUNT_BYTES: usize = 4;
const WORD_BYTES: usize = 2;

/// Metadata supplied by the caller or an outer container, outside the game frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CodecContext<'a> {
    pub codec_id: u16,
    pub revision: u16,
    pub termination_profile: &'a str,
    pub payload_len: usize,
}

impl CodecContext<'static> {
    /// Selects draft codec 1/1 for an exact expected payload byte length.
    pub const fn v1(payload_len: usize) -> Self {
        Self {
            codec_id: CODEC_ID,
            revision: CODEC_REVISION,
            termination_profile: TERMINATION_PROFILE,
            payload_len,
        }
    }
}

impl<'a> From<&'a EncodedChunk> for CodecContext<'a> {
    fn from(chunk: &'a EncodedChunk) -> Self {
        Self {
            codec_id: chunk.codec_id,
            revision: chunk.revision,
            termination_profile: &chunk.termination_profile,
            payload_len: chunk.payload_len,
        }
    }
}

impl CodecContext<'_> {
    pub(crate) fn validate(self, limits: &CodecLimits) -> Result<(), CodecError> {
        if self.codec_id != CODEC_ID {
            return Err(CodecError::UnsupportedCodec(self.codec_id));
        }
        if self.revision != CODEC_REVISION {
            return Err(CodecError::UnsupportedRevision(self.revision));
        }
        if self.termination_profile != TERMINATION_PROFILE {
            return Err(CodecError::UnsupportedProfile);
        }
        limit(
            self.payload_len,
            limits.max_output_bytes,
            Resource::OutputBytes,
        )
    }
}

/// Structural framing failures. Chess legality and codec semantics use [`CodecError`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameError {
    TruncatedHeader,
    ImpossibleGameCount,
    TruncatedGame,
    InvalidPlyCount(usize),
    ReservedMoveBit,
    InvalidPromotion(u8),
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader => f.write_str("truncated frame header"),
            Self::ImpossibleGameCount => f.write_str("declared games cannot fit in the frame"),
            Self::TruncatedGame => f.write_str("truncated frame game"),
            Self::InvalidPlyCount(count) => write!(f, "invalid game ply count {count}"),
            Self::ReservedMoveBit => f.write_str("reserved move bit is set"),
            Self::InvalidPromotion(code) => write!(f, "invalid wire promotion code {code}"),
        }
    }
}

impl Error for FrameError {}

impl From<FrameError> for CodecError {
    fn from(error: FrameError) -> Self {
        Self::Frame(error)
    }
}

/// Packs an already normalized move into a numerical wire word.
pub const fn pack_move_word(mv: NormalizedMove) -> u16 {
    let (from, to, promotion) = mv.components();
    from as u16 | (to as u16) << 6 | (promotion as u16) << 12
}

/// Checks wire fields and unpacks a move. Position legality requires replay.
pub fn unpack_move_word(word: u16) -> Result<NormalizedMove, CodecError> {
    if word & 0x8000 != 0 {
        return Err(FrameError::ReservedMoveBit.into());
    }
    let promotion = (word >> 12) as u8;
    if promotion > 4 {
        return Err(FrameError::InvalidPromotion(promotion).into());
    }
    let from = (word & 0x3f) as u8;
    let to = ((word >> 6) & 0x3f) as u8;
    Ok(NormalizedMove::try_new(from, to, promotion)?)
}

/// Validates an in-memory chunk by replay, then serializes it as a canonical frame.
pub fn serialize_frame(chunk: &EncodedChunk, limits: &CodecLimits) -> Result<Vec<u8>, CodecError> {
    let size = frame_size(chunk, limits)?;
    replay_chunk(chunk, limits, false)?;
    write_frame(chunk, size)
}

/// Parses and validates a complete frame, including semantic replay without collecting payload bytes.
pub fn parse_frame(
    bytes: &[u8],
    context: &CodecContext<'_>,
    limits: &CodecLimits,
) -> Result<EncodedChunk, CodecError> {
    let chunk = read_frame(bytes, *context, limits)?;
    replay_chunk(&chunk, limits, false)?;
    Ok(chunk)
}

/// Encodes a bounded payload directly to the canonical binary game representation.
pub fn encode_binary(input: &[u8], limits: &CodecLimits) -> Result<Vec<u8>, CodecError> {
    limit(input.len(), limits.max_input_bytes, Resource::InputBytes)?;
    limit(input.len(), limits.max_output_bytes, Resource::OutputBytes)?;
    limit(COUNT_BYTES, limits.max_frame_bytes, Resource::FrameBytes)?;
    // A capacity hint from measured 1 MiB frames; the actual wire size is checked below.
    let estimate = input.len().saturating_mul(5).saturating_add(COUNT_BYTES);
    let mut frame = Vec::new();
    frame
        .try_reserve_exact(estimate.min(limits.max_frame_bytes))
        .map_err(|_| CodecError::AllocationFailed)?;
    frame.resize(COUNT_BYTES, 0);
    let count = encode_games(input, limits, |moves, total_moves| {
        check_plies(moves.len(), limits)?;
        limit(total_moves, limits.max_decode_work, Resource::DecodeWork)?;
        let size = add(frame.len(), multiply(WORD_BYTES, add(1, moves.len())?)?)?;
        limit(size, limits.max_frame_bytes, Resource::FrameBytes)?;
        if size > frame.capacity() {
            let capacity = frame
                .capacity()
                .saturating_mul(2)
                .max(size)
                .min(limits.max_frame_bytes);
            frame
                .try_reserve_exact(capacity - frame.len())
                .map_err(|_| CodecError::AllocationFailed)?;
        }
        append_game(&mut frame, moves)?;
        Ok(())
    })?;
    let count = u32::try_from(count).map_err(|_| CodecError::ArithmeticOverflow)?;
    frame[..COUNT_BYTES].copy_from_slice(&count.to_le_bytes());
    Ok(frame)
}

/// Parses and recovers the payload in one semantic replay.
pub fn decode_binary(
    bytes: &[u8],
    context: &CodecContext<'_>,
    limits: &CodecLimits,
) -> Result<Vec<u8>, CodecError> {
    let frame = FrameReader::new(bytes, *context, limits)?;
    let moves = frame.visit(limits, |_, words| {
        word_moves(words).try_for_each(|mv| mv.map(drop))
    })?;
    let mut replay = Replay::new(context.payload_len, moves, true)?;
    frame.visit(limits, |last, words| {
        replay.play_game(word_moves(words), last)
    })?;
    replay.finish()
}

fn check_plies(count: usize, limits: &CodecLimits) -> Result<(), CodecError> {
    if count == 0 || count > usize::from(GAME_PLY_LIMIT) {
        return Err(FrameError::InvalidPlyCount(count).into());
    }
    limit(count, limits.max_plies_per_game, Resource::PliesPerGame)
}

fn check_totals(games: usize, moves: usize, limits: &CodecLimits) -> Result<(), CodecError> {
    check_size(games, moves, limits)?;
    limit(moves, limits.max_decode_work, Resource::DecodeWork)
}

fn frame_size(chunk: &EncodedChunk, limits: &CodecLimits) -> Result<usize, CodecError> {
    CodecContext::from(chunk).validate(limits)?;
    let games = chunk.games.len();
    u32::try_from(games).map_err(|_| CodecError::ArithmeticOverflow)?;
    check_totals(games, 0, limits)?;
    let mut total = 0;
    for moves in &chunk.games {
        check_plies(moves.len(), limits)?;
        total = add(total, moves.len())?;
        check_totals(games, total, limits)?;
    }
    let size = add(COUNT_BYTES, multiply(WORD_BYTES, add(games, total)?)?)?;
    limit(size, limits.max_frame_bytes, Resource::FrameBytes)?;
    Ok(size)
}

fn write_frame(chunk: &EncodedChunk, size: usize) -> Result<Vec<u8>, CodecError> {
    let count = u32::try_from(chunk.games.len()).map_err(|_| CodecError::ArithmeticOverflow)?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(size)
        .map_err(|_| CodecError::AllocationFailed)?;
    bytes.extend_from_slice(&count.to_le_bytes());
    for game in &chunk.games {
        append_game(&mut bytes, game)?;
    }
    Ok(bytes)
}

fn append_game(bytes: &mut Vec<u8>, moves: &[NormalizedMove]) -> Result<(), CodecError> {
    let plies = u16::try_from(moves.len()).map_err(|_| CodecError::ArithmeticOverflow)?;
    bytes.extend_from_slice(&plies.to_le_bytes());
    for &mv in moves {
        bytes.extend_from_slice(&pack_move_word(mv).to_le_bytes());
    }
    Ok(())
}

fn read_frame(
    bytes: &[u8],
    context: CodecContext<'_>,
    limits: &CodecLimits,
) -> Result<EncodedChunk, CodecError> {
    let frame = FrameReader::new(bytes, context, limits)?;
    let mut games = Vec::new();
    games
        .try_reserve_exact(frame.count)
        .map_err(|_| CodecError::AllocationFailed)?;
    frame.visit(limits, |_, words| {
        let mut game = Vec::new();
        game.try_reserve_exact(words.len() / WORD_BYTES)
            .map_err(|_| CodecError::AllocationFailed)?;
        for mv in word_moves(words) {
            game.push(mv?);
        }
        games.push(game);
        Ok(())
    })?;
    Ok(EncodedChunk {
        codec_id: context.codec_id,
        revision: context.revision,
        termination_profile: context.termination_profile.into(),
        payload_len: context.payload_len,
        games,
    })
}

fn word_moves(words: &[u8]) -> impl Iterator<Item = Result<NormalizedMove, CodecError>> + '_ {
    words
        .chunks_exact(WORD_BYTES)
        .map(|pair| unpack_move_word(u16::from_le_bytes([pair[0], pair[1]])))
}

struct FrameReader<'a> {
    body: &'a [u8],
    count: usize,
}

impl<'a> FrameReader<'a> {
    fn new(
        bytes: &'a [u8],
        context: CodecContext<'_>,
        limits: &CodecLimits,
    ) -> Result<Self, CodecError> {
        limit(bytes.len(), limits.max_frame_bytes, Resource::FrameBytes)?;
        context.validate(limits)?;
        crate::bits::bit_len(context.payload_len)?;
        let (header, body) = bytes
            .split_first_chunk::<COUNT_BYTES>()
            .ok_or(FrameError::TruncatedHeader)?;
        let count = usize::try_from(u32::from_le_bytes(*header))
            .map_err(|_| CodecError::ArithmeticOverflow)?;
        limit(count, limits.max_games, Resource::Games)?;
        // Every declared game needs a count word and at least one move word.
        if count > body.len() / (2 * WORD_BYTES) {
            return Err(FrameError::ImpossibleGameCount.into());
        }
        if count == 0 && context.payload_len != 0 {
            return Err(CodecError::Truncated);
        }
        if count != 0 && context.payload_len == 0 {
            return Err(CodecError::TrailingData);
        }
        check_totals(count, count, limits)?;
        Ok(Self { body, count })
    }

    fn visit(
        &self,
        limits: &CodecLimits,
        mut on_game: impl FnMut(bool, &'a [u8]) -> Result<(), CodecError>,
    ) -> Result<usize, CodecError> {
        let mut remaining = self.body;
        let mut moves = 0;
        for index in 0..self.count {
            let (header, body) = remaining
                .split_first_chunk::<WORD_BYTES>()
                .ok_or(FrameError::TruncatedGame)?;
            let plies = usize::from(u16::from_le_bytes(*header));
            check_plies(plies, limits)?;
            let (words, rest) = body
                .split_at_checked(multiply(plies, WORD_BYTES)?)
                .ok_or(FrameError::TruncatedGame)?;
            let games_left = self.count - index - 1;
            if games_left > rest.len() / (2 * WORD_BYTES) {
                return Err(FrameError::TruncatedGame.into());
            }
            moves = add(moves, plies)?;
            check_totals(self.count, add(moves, games_left)?, limits)?;
            on_game(games_left == 0, words)?;
            remaining = rest;
        }
        if !remaining.is_empty() {
            return Err(CodecError::TrailingData);
        }
        Ok(moves)
    }
}
