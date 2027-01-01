# Commit and snapshot policy

**Status** — Planned · Phase 2 and 4

Keeps version checks and atomic publication in the catalog writer boundary. Database and object operations stage work before requesting a commit.

- **Planned dependencies** — Catalog internals and redb's transaction interface.
- **Interface** — Pin a committed snapshot, compare an expected head and publish a commit or conflict.
- **Verification** — Exercise writer races, stale compare-and-set, restart after commit and snapshot lease cleanup.

[Design reference](../../../docs/specifications/database.md#transactions-and-history) · [Related contract](../../../docs/adr/0004-transactional-persistence.md)
