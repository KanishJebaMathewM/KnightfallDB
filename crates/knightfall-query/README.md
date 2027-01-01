# Query engine

**Status** — Planned · Phase 5

Runs the supported read-only SQL subset over an authorized pinned snapshot. The database remains the authority for schemas and rows.

- **Planned dependencies** — Apache DataFusion, Apache Arrow and the database snapshot interfaces.
- **Interface** — Validate and execute a bounded query, returning streamed result batches with cancellation.
- **Verification** — Compare results with an independent oracle and test pushdown, isolation and work limits.

[Design reference](../../docs/specifications/database.md#query-execution) · [Related contract](../../docs/adr/0005-analytical-queries.md)
