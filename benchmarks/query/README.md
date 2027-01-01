# Query benchmarks

**Status** — Planned · Phase 5 onward

Measures authorized scans, decode cost and SQL throughput on fixed schemas and snapshots.

- **Planned dependencies** — Query engine, Arrow, deterministic table data and reference results.
- **Interface** — Latency, rows scanned or returned, and peak memory by query and selectivity.
- **Verification** — Verify results and report pushdown, caching and snapshot assumptions.

[Design reference](../../docs/specifications/database.md#query-execution) · [Related contract](../../docs/benchmarks/methodology.md)
