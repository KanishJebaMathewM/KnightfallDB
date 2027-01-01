# Compatibility tests

**Status** — Planned · Phase 1C and 2

Verifies reader interoperability, revision handling and migration across archived canonical fixtures.

- **Planned dependencies** — Codec and container contracts, golden fixtures and an independent decoder.
- **Interface** — Encode/decode cross-checks and a reader/writer revision matrix.
- **Verification** — Check previous revisions, unknown mandatory flags, rollback safety and exact bytes.

[Design reference](../../docs/specifications/container.md) · [Related contract](../../docs/adr/0014-persisted-compatibility.md)
