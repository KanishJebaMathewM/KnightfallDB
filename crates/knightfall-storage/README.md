# Payload storage

**Status** — Planned · Phase 2

Defines durable immutable chunk operations and provider capability requirements. Catalog publication consumes receipts only after durable writes.

- **Planned dependencies** — Provider implementations through a narrow contract and versioned format types at the integration boundary.
- **Interface** — Stage, verify, read and reclaim immutable chunks using opaque handles and receipts.
- **Verification** — Inject short writes, missing objects and crashes around durable publication.

[Design reference](../../docs/architecture/system.md#external-chunk-commit-and-recovery) · [Related contract](../../docs/adr/0007-metadata-and-payload.md)
