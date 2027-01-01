# Operational and project metrics

**Status** — Planned · Phase 3 and 8

Defines counters, timings and resource measurements for jobs and storage and supports authorized aggregates for Studio. Metric labels and events exclude secrets and payload data.

- **Planned dependencies** — A reviewed tracing and metrics stack, plus service and job instrumentation.
- **Interface** — Report bounded counters and histograms and query project-scoped aggregates via the API.
- **Verification** — Check counter correctness on retries and cancellation, label cardinality and sensitive-data exclusion.

[Design reference](../../docs/benchmarks/methodology.md) · [Related contract](../../docs/product/vision.md)
