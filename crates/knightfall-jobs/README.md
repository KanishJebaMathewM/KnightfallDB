# Bounded worker engine

**Status** — Planned · Phase 3

Admits chunks under byte and work budgets, schedules processing, and emits ordered results. Individual codecs remain synchronous and unaware of queues.

- **Planned dependencies** — Tokio for stream orchestration, Rayon for CPU work and codec and format interfaces.
- **Interface** — Submit, cancel and observe bounded chunk jobs with order-preserving completion.
- **Verification** — Check backpressure, cancellation, cleanup, restart checkpoints and ordering under slow workers.

[Design reference](../../docs/architecture/system.md#job-flow-and-bounds) · [Related contract](../../docs/adr/0009-independent-chunks.md)
