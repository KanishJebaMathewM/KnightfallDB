# Database index policy

**Status** — Planned · Phase 4

Owns typed ordered keys, uniqueness rules and index rebuilds. Index changes publish in the same catalog transaction as their row changes.

- **Planned dependencies** — Database schema and comparison rules plus catalog transaction primitives.
- **Interface** — Derive keys from canonical values and maintain indexes within the row commit.
- **Verification** — Check NULL and collation semantics, uniqueness races, rebuild interruption and scan equivalence.

[Design reference](../../../docs/specifications/database.md#catalog-and-rows) · [Related contract](../../../docs/adr/0004-transactional-persistence.md)
