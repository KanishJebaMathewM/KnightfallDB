# Deterministic binary-to-chess codec

Phase 1C implements draft codec ID 1, revision 1 and termination profile `kf-experimental-termination-v1`. The input is a bounded byte slice. The representation contains the byte length, codec identity and ordered sequences of canonical chess moves. Payload recovery derives ranks during replay.

```rust
use knightfall_codec::{CodecLimits, decode_chunk, encode_chunk};

let limits = CodecLimits::default();
let original = b"Hello KnightfallDB!";
let chunk = encode_chunk(original, &limits).unwrap();
assert_eq!(decode_chunk(&chunk, &limits).unwrap(), original);
```

Each game starts at the standard position. From `N` sorted legal moves, the first `2^floor(log2(N))` carry ranks. Bits are read most significant first, including across byte boundaries. A forced move consumes zero bits. A partially used final rank fills its low-order bits with zeros. Replay enforces legal and encodable moves, the required game boundaries, zero padding, and exact payload completion. The in-memory chunk can be assembled by callers, so pass external values through `decode_chunk` before relying on their contents.

The fixed termination policy and 256-ply limit are compatibility inputs. Each new game starts with a four-bit move, or carries all remaining bits if fewer than four remain. An ongoing game has at most 256 plies, so a sequence of forced moves either ends at a move with nonzero capacity or reaches a terminal game followed by a fresh, four-bit position. Empty input produces zero games.

## Resource controls

| Limit | Default |
| --- | ---: |
| Input bytes | 1 MiB |
| Recovered bytes | 1 MiB |
| Games | 262,144 |
| Moves | 4,194,304 |
| Logical encoded bytes | 32 MiB |
| Binary frame bytes | 16 MiB |
| Plies per framed game | 256 |
| Decode work | 4,194,304 replay plies |

Every configured limit must be satisfied. Encoded bytes count one native Rust vector header per game and the normalized move elements. The estimate excludes allocator rounding, unused vector capacity, fixed chunk metadata and the transient chess state. The state is bounded to one game and its legal-move list. Each replay ply, including a forced move, costs one work unit. Decoding checks counts and a conservative bit-capacity bound before reserving the output buffer. It returns typed errors without partial output. Default limits are per operation and are not throughput or supported dataset-size guarantees.

## Binary frames

`encode_binary` encodes and serializes an input slice. `serialize_frame` validates and serializes a caller-supplied chunk. `parse_frame` checks the wire layout and replays the games before returning the in-memory chunk. `decode_binary` validates the same structure over borrowed words and returns bytes in one replay. The direct binary paths avoid retaining all normalized moves. Pass a `CodecContext` from the caller, for example `CodecContext::v1(expected_bytes)`. The `pack_move_word` and `unpack_move_word` helpers handle numeric fields, with positional legality checked during replay.

A `FrameError` identifies invalid structural fields. The existing chess and codec errors cover legality, padding, rank, termination and exact payload exhaustion. The parser checks actual byte availability before per-game allocation. Its framing admission limits and the existing representation and replay limits apply independently. See the [wire layout](../../docs/specifications/game-framing.md).

## Demonstration and independent verification

```sh
cargo run --locked --release -p knightfall-codec --example round_trip
cargo run --locked --release -p knightfall-codec --example round_trip -- --text "Hello KnightfallDB!"
cargo run --locked --release -p knightfall-codec --example round_trip -- --file path/to/small-file
```

The example prints canonical coordinate moves for inputs up to 64 bytes. Read the [codec specification](../../docs/specifications/chess-codec.md), [lifecycle policy](../../docs/specifications/game-lifecycle.md), [reference guide](fixtures/README.md) and [benchmark results](../../benchmarks/codec/README.md). The [CLI](../knightfall-cli/README.md) can write and recover a portable block. See the [compatibility decision](../../docs/adr/0018-codec-compatibility-readiness.md), [fuzzing guide](../../fuzz/README.md), and [resource safety review](../../docs/security/codec-review.md). Strict FIDE adjudication remains open.
