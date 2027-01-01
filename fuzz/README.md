# Fuzz targets

**Status** — Planned · Phase 1C onward

Holds bounded malformed-input harnesses for codec and format parsers, then other exposed parsers as implemented.

- **Planned dependencies** — cargo-fuzz and the same public parsing interfaces used by callers.
- **Interface** — Reproducible target entry points and minimized public synthetic seeds.
- **Verification** — Check panic freedom and work limits, then add regressions for confirmed failures.

[Design reference](../docs/specifications/chess-codec.md) · [Related contract](../docs/security/threat-model.md)
