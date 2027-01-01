# Draft binary game framing

For codec ID 1, revision 1, each frame represents ordered standard-chess game histories. The caller supplies the exact expected payload byte length, codec ID, revision, and `kf-experimental-termination-v1` profile as [codec context](../../crates/knightfall-codec/README.md). Codec 1/1 fixes the administrative cutoff at 256 individual plies. The frame has no magic, length field for the recovered payload, profile identifier, checksum, or separate copy of the payload. The proposed [archive container](container.md) is independently versioned.

## Wire layout

All integers are unsigned little-endian. The game count is at offset zero.

| Offset | Size (bytes) | Field |
| --- | ---: | --- |
| 0 | 4 | Game count, unsigned 32-bit |
| `s` | 2 | Ply count for the next game, unsigned 16-bit |
| `s + 2 + 2i` | 2 | Move word for zero-based ply `i` |

The first game starts at offset 4. After a game with `P` plies the next starts at `s + 2 + 2P`. Each game has 1–256 plies. No alignment bytes or trailers follow the last move. A frame for `G` games and `M` plies occupies exactly `4 + 2G + 2M` bytes. An empty payload is exactly `00 00 00 00`.

| Move-word bits | Field |
| --- | --- |
| 0–5 | Origin square |
| 6–11 | Destination square |
| 12–14 | Promotion. 0 is none, 1 knight, 2 bishop, 3 rook, 4 queen. Codes 5–7 are invalid. |
| 15 | Reserved zero |

Square numbers are `rank_index * 8 + file_index`, from a1 = 0 through h8 = 63. Castling uses the king's destination and en passant uses the pawn's landing square. Matching origin and destination can pass numeric field validation and will fail legal replay. A bitwise-valid word alone supplies no board-position guarantees.

## Validation and limits

The reader checks the input byte budget and caller context, then checks the game count against the game budget and the available bytes. Each declared game needs at least four bytes. Before allocating each game's move buffer, the parser verifies the ply count, available words and aggregate limits. It rejects impossible game declarations, invalid counts, truncated fields, reserved bits, unsupported promotion codes and trailing bytes. Counts, offsets and aggregate sizes use checked operations. The source bytes are borrowed.

The parser keeps that structurally parsed result internal. Public `parse_frame` returns an in-memory chunk after complete semantic replay. `decode_binary` validates borrowed move words before one semantic replay and avoids building an in-memory game collection. Replay derives each move's bits from the [canonical rank](chess-codec.md), checks legality and terminal boundaries, and requires exact recovery and zero padding. The validating serializer applies the same replay. The direct encoder writes each finished game from the encoding pass into the bounded frame buffer.

The [codec guide](../../crates/knightfall-codec/README.md) lists default limits. Frame bytes, games, plies per game, aggregate moves, logical in-memory bytes, expected output bytes and replay work have separate controls. A caller may lower the permitted plies per game as a rejection threshold. This does not change the 256-ply codec boundary. Validation can succeed for a mutation that happens to encode a different valid payload. Accidental corruption detection, cryptographic authentication and confidentiality require separate archive mechanisms.

The frame and codec identifiers remain draft under the [Phase 1E compatibility decision](../adr/0018-codec-compatibility-readiness.md). The regression fixtures preserve the existing bytes.
