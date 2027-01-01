# Chunk codec

**Status** — Planned · Phase 1C

Owns deterministic byte-to-move rank mapping, framed game replay and codec version dispatch. The caller supplies bounded byte slices and work limits.

- **Planned dependencies** — knightfall-chess and standard Rust for the initial codec.
- **Interface** — Encode and decode a bounded chunk by codec ID and revision, returning typed errors.
- **Verification** — Pin golden round trips, verify malformed ranks and reset boundaries, and compare with an independent decoder.

[Design reference](../../docs/specifications/chess-codec.md) · [Related contract](../../docs/specifications/game-lifecycle.md)
