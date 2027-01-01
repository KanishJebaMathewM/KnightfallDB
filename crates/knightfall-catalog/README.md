# Transactional catalog

**Status** — Planned · Phase 2 and 4

Owns durable metadata, schemas, committed manifests, snapshot pins and commit bookkeeping. Physical payload access belongs to storage.

- **Planned dependencies** — redb and shared metadata types selected at implementation.
- **Interface** — Open a pinned read snapshot and atomically publish validated metadata changes.
- **Verification** — Test conflict detection, crash recovery, durable visibility and snapshot retention.

[Design reference](../../docs/specifications/database.md) · [Related contract](../../docs/adr/0004-transactional-persistence.md)
