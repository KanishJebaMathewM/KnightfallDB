# Draft fixed-bit chess codec

Codec ID 1, revision 1. Draft identifiers can change before the first compatibility release. The contract is byte-exact: decoding a successfully encoded chunk yields the original bytes, including zero bytes and invalid UTF-8.

## Legal move order

Every game begins from the standard initial chess position. Chess960 and custom FEN are outside this revision. Generate every legal move under the [FIDE Laws of Chess](https://handbook.fide.com/chapter/e012023). Assign each square `rank * 8 + file` with a1 = 0, h8 = 63. Normalize moves to `(from, to, promotion)` and sort lexicographically by those unsigned integers. Promotion codes are 0 for none, 1 knight, 2 bishop, 3 rook, 4 queen. Castling uses the king landing square c1/g1/c8/g8. Translate any king-to-rook library representation at the adapter boundary. En passant uses the pawn landing square. Duplicate normalized moves are an adapter error. No library iteration order, SAN string, locale, or hash iteration participates in sorting.

Initial ordered prefix: b1a3, b1c3, g1f3, g1h3, a2a3, a2a4. These are ranks 0–5 under the proposed order. With 20 legal initial moves, only ranks 0–15 carry payload.

## Bit mapping and game boundaries

Consume bytes most-significant bit first. With N legal moves, use integer `k = floor(log2(N))` for N > 0. Interpret the next k bits as an unsigned big-endian rank and apply the corresponding move. With N = 1, the sole move has rank zero and consumes zero bits. If 1 through k-1 payload bits remain, place them in the high bits of the rank and fill lower positions with zero. Stop immediately when the payload is exhausted. An empty chunk produces no games. Partial bytes never cross chunk boundaries because the caller supplies byte slices and an exact transformed byte length.

With payload remaining, reset only when the game outcome becomes terminal under the Phase 1B lifecycle contract. Codec 1/1 fixes the 256-ply limit. Count the initial position and each resulting position for repetition. A repeat key includes side to move, piece arrangement, remaining castling rights, and en passant availability only if an en passant capture is legal. Use exact equality. In order of precedence, terminate on checkmate, stalemate, a dead position proven by the profile, fivefold repetition, 150 halfmoves or the administrative limit. The codec makes no optional draw claims. See the [game lifecycle contract](game-lifecycle.md). At the 256-ply administrative cutoff, the game may be unfinished. The next game starts with full initial rights and fresh counters. The first move in every fresh game carries up to four bits, so a bounded series of forced moves cannot stall encoding indefinitely.

The draft profile identifier is `kf-experimental-termination-v1`. Its dead-position proofs cover only bare kings and one bishop or knight against a bare king. Unknown positions can continue until another outcome applies. Strict FIDE adjudication and PGN interoperability remain open research. In-memory rank mapping and replay have an independent reference. Phase 1D implements the game frame and verifies its exact bytes. Codec, profile, and frame compatibility remain draft.

## In-memory decoding

The implemented [Rust API](../../crates/knightfall-codec/README.md) accepts an expected byte length, codec identity, and ordered games. It derives ranks from canonical legal moves during replay and checks that the last rank has zero padding and that no moves follow payload exhaustion. It rejects unsupported identity fields, excess size or work, illegal ranks and premature or missing resets.

## Phase 1D binary framing

The [binary framing specification](game-framing.md) defines field offsets, public validation stages, and operational limits. The block starts with a little-endian u32 game count. Each game has a little-endian u16 ply count 1–256 followed by that many little-endian u16 move words. A move word packs from in bits 0–5, to in bits 6–11, promotion in bits 12–14, and reserved zero in bit 15. Game order and move order are significant. Reject trailing bytes, impossible counts, nonzero reserved bits, invalid promotion codes, illegal moves, and legal moves with ranks outside the first 2^k entries. Reconstruct k bits for each move. At the declared byte boundary, require zero padding and reject any further moves or games. Reject early resets, missing resets, or input ending before all declared bytes. The final game can end immediately after payload exhaustion. For empty transformed payload the abstract block is four zero bytes. The container represents an empty archive with zero blocks.

A chunk codec receives an exact immutable codec ID and revision, a bounded input or expected output length, and explicit work limits. It returns a deterministic block or a typed error. It owns no I/O, scheduling, secrets, or manifests. Registry resolution must fail for unknown revisions. Each future codec declares its determinism, memory/work envelope, streaming capabilities, and representation constraints. No arbitrary native plugins in a hosted server. Alternative position, binary, image, QR, and audio representations would need distinct identifiers and independent review.

## Validation and research

Test all byte values, empty and 1-byte input, a reproducible random corpus, forced moves, mate, stalemate, dead positions, repeat identity, pawn/capture clock reset, castling normalization, en passant, all promotions, partial final ranks, and malformed frames. Record chunks, normalized moves, frame bytes, and exact outputs as golden fixtures. Compare against an independent move generator and decoder before committing to compatibility. A 10 MiB end-to-end baseline is an experiment gated on the framed reader and writer.

Compare mixed-radix, arithmetic and range coding with the fixed-bit baseline. Measure capacity-aware selection, game caps, rank packing, game IDs, dictionary and adaptive methods against the same corpus. Treat alternative initial positions as a separate codec. Every candidate must preserve determinism and exact recoverability under bounded resource use.
