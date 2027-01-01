# Embedded database

**Status** — Planned · Phase 4

Provides schema validation, typed CRUD, constraints and history over catalog snapshots. Logical rows reference stored payloads through the storage and codec contracts.

- **Planned dependencies** — Catalog, format, storage and the proposed canonical row representation.
- **Interface** — Create schemas, read a versioned row and apply a validated batch of mutations.
- **Verification** — Check schema evolution, atomic constraints, history and snapshot visibility.

[Design reference](../../docs/specifications/database.md) · [Related contract](../../docs/adr/0015-pure-and-hybrid-storage.md)
