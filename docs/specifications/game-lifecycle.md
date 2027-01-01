# Game lifecycle and termination

Phase 1B implements the draft profile `kf-experimental-termination-v1` in [knightfall-chess](../../crates/knightfall-chess/README.md).

## Game contract

`Game` starts at the standard initial position and accepts only Phase 1A `NormalizedMove` values. It owns the position, ordered accepted moves, ply count, halfmove clock, exact occurrence table, profile, administrative limit and outcome. The public API uses Knightfall types and numeric move fields. Generate canonical legal moves through `Game::position().legal_moves()`. Position-level moves remain available for inspection after game termination. A replay caller checks `Game::outcome()` before consuming another move or opening another game.

A successful `Game::play` appends exactly one move, records the resulting position and returns its adjudicated outcome. Rejected moves and counter errors preserve all state. Once terminal, `Game::play` returns `GameError::Terminated` with the recorded outcome. `Game::reset` retains the profile and limit and clears all previous game state, including castling and repetition history. Production initialization always uses standard chess.

## Exact repetition and clocks

The initial position counts once. Count each successful resulting position, including the final one. A position identity contains piece placement and color, side to move, all four standard castling rights, and the en passant target square only if at least one such capture is legal. A pin, an unresolved check, or absence of an adjacent capturing pawn can make a nominal en passant square irrelevant. An temporarily blocked castle still has its right until a move causes it to be lost. Fullmove and halfmove counters are excluded.

The implementation stores six piece bitboards, white occupancy (black is implicit), side and rights flags, and the optional legal en passant square. A hash table accelerates counting using exact equality of all fields. Hash seed and iteration order have no effect on adjudication. Identity fields and hashes have no wire format.

The independent checked `u16` halfmove clock counts individual plies. It starts at zero, resets on any pawn move or capture (including en passant and promotions), and increments on quiet non-pawn moves, including castling. Threefold repetition and 100 halfmoves are claim thresholds. The profile makes no draw claims.

## Terminal precedence

Apply the first matching condition after each successful move.

1. **Checkmate**. No legal reply while in check. The mover won.
2. **Stalemate**. No legal reply while out of check.
3. **Proven dead position**. Bare kings, one bishop against a bare king, or one knight against a bare king. Other material and blocked structures remain unresolved by this recognizer. See [ADR 17](../adr/0017-dead-position-termination.md).
4. **Fivefold repetition**. The resulting position identity appears for the fifth time.
5. **75-move automatic draw**. The halfmove clock reaches 150.
6. **Administrative ply limit**. The number of accepted plies reaches the configured boundary.

Otherwise the game is ongoing. The administrative outcome ends the codec's move history. An eventual PGN exporter may need the unfinished marker `*` for that history. Some FIDE dead positions remain playable under the draft profile, so strict FIDE adjudication and PGN interoperability require separate validation.

## Resource bounds and Phase 1C

The proposed codec limit is 256 individual plies. The API allows limits from 1 through 256. Each game retains at most 256 accepted moves and 257 distinct position identities, and occurrence counts sum to accepted plies plus one. Move application stages one board copy and performs checked arithmetic before updating the game. A move-existence check short-circuits without sorting or allocating a legal move list. En passant legality checks examine only possible capturers when a nominal target exists. Map growth and any hash collisions are bounded by the game limit. The current implementation performs no reachability search during replay.

Phase 1C should use this API to test canonical rank mapping in both directions, then add bounded framing fixtures and validate resets, padding and payload exhaustion. Keep profile and limit explicit in any compatibility proposal. No format compatibility is frozen by Phase 1B.
