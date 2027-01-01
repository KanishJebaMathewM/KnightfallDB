# Shared fixtures

**Status** — Planned · Phase 1C onward

Stores small synthetic inputs shared by compatibility and cross-component tests. Each fixture needs provenance, a seed if generated, and expected results.

- **Planned dependencies** — Published format specifications and deterministic fixture generators when available.
- **Interface** — Versioned payload, expected encoding and error records.
- **Verification** — Verify fixture digests, known seeds and malformed-input coverage.

[Design reference](../../docs/specifications/chess-codec.md) · [Related contract](../../docs/adr/0014-persisted-compatibility.md)
