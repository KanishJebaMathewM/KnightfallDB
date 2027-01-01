# Chess benchmarks

**Status** — Planned · Phase 1C onward

Measures move generation and game replay independently of byte encoding.

- **Planned dependencies** — The chess adapter, curated positions and reproducible replay histories.
- **Interface** — Per-position and per-ply measurements of runtime and allocation.
- **Verification** — Check replay correctness and use repeatable cases spanning branching factors and termination paths.

[Design reference](../../crates/knightfall-chess/README.md) · [Related contract](../../docs/benchmarks/methodology.md)
