# Filesystem provider

**Status** — Planned · Phase 2

Stages payloads under an operator-owned root and publishes immutable files only when platform-specific durability checks pass.

- **Planned dependencies** — Rust filesystem APIs and the storage contract.
- **Interface** — Stage a block, verify its durable receipt and stream an immutable range.
- **Verification** — Check path containment, flush and rename failure, restart visibility and supported platform guarantees.

[Design reference](../../docs/operations/self-hosting.md) · [Related contract](../../docs/architecture/system.md#external-chunk-commit-and-recovery)
