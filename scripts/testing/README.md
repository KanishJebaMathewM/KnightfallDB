# Test orchestration scripts

**Status** — Planned · Phase 1C onward

Runs cross-component suites with test-only dependencies and synthetic temporary state. Existing crate-local verification remains directly runnable.

- **Planned dependencies** — Cargo tests, pinned Python references and opt-in test infrastructure.
- **Interface** — Suite selection and concise output that preserves failing case identifiers.
- **Verification** — Check exit status, cleanup and reproducibility in both local and CI paths.

[Design reference](../../docs/development/guide.md) · [Related contract](../../tests/README.md)
