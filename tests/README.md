# Cross-component tests

**Status** — Planned · Phase 1C onward

Groups suites that exercise published contracts across crates or implementations. Local unit tests and current chess reference fixtures stay with their crates.

- **Planned dependencies** — Cargo tests and opt-in reference tools appropriate to each suite.
- **Interface** — Documented suite entry points, fixtures and reproducible reports.
- **Verification** — Separate fast regressions from integration and failure-injection jobs.

[Design reference](../docs/development/guide.md) · [Related contract](../crates/knightfall-chess/README.md)
