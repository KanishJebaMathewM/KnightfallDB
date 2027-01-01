# HTTP API

**Status** — Planned · Phase 7

Maps REST requests and responses to authorized database, object, query and job operations. The server assembles these modules in one process.

- **Planned dependencies** — Axum, Tokio, OpenAPI tooling and engine service interfaces.
- **Interface** — Expose versioned resources, typed errors, conditional writes and idempotency receipts.
- **Verification** — Validate contract snapshots, retries, error mapping and tenant boundaries.

[Design reference](../../docs/api/rest.md) · [Related contract](../../docs/adr/0013-api-and-sdk-versions.md)
