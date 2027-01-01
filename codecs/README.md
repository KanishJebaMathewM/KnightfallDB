# Additional codec profiles

**Status** — Planned · Phase 9

Houses proposals, compatibility evidence and fixtures for alternative representations. Implementations register explicitly through the engine codec contract.

- **Planned dependencies** — Codec registry and independently specified profile revisions.
- **Interface** — Profile metadata, bounded encode and decode contracts and migration evidence.
- **Verification** — Require deterministic golden fixtures, an independent reader and comparisons on a shared corpus.

[Design reference](../docs/specifications/chess-codec.md) · [Related contract](../docs/adr/0014-persisted-compatibility.md)
