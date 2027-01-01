# Recovery tests

**Status** — Planned · Phase 2 onward

Validates state after interrupted writes, restarts, retry and reclaim operations. Recovery tests use disposable stores.

- **Planned dependencies** — Provider implementations, catalog and test-only fault injection.
- **Interface** — Repeatable failure points and assertions over visible state after restart.
- **Verification** — Cover every publication boundary, including the lost response after a committed write.

[Design reference](../../docs/architecture/system.md#external-chunk-commit-and-recovery) · [Related contract](../../docs/operations/self-hosting.md)
