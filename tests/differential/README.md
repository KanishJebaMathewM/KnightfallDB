# Differential tests

**Status** — Planned · Phase 1C onward

Compares independently specified behavior across codec, database and query boundaries. The existing Python chess comparison remains crate-local.

- **Planned dependencies** — Independent reference implementations pinned outside production runtime dependencies.
- **Interface** — Seeded corpora and semantic comparison results that identify failing cases.
- **Verification** — Check full round trips and query semantics, and document intentional profile differences.

[Design reference](../../crates/knightfall-chess/README.md) · [Related contract](../../docs/specifications/database.md)
