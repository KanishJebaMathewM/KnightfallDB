# Compression transforms

**Status** — Planned · Phase 2

Applies a profile-defined compression transform before encryption and chess encoding. Limits output during decompression and records the settings needed for recovery.

- **Planned dependencies** — Zstandard through a reviewed binding and the container profile contract.
- **Interface** — Compress a bounded input and restore only the declared, permitted output length.
- **Verification** — Test empty and incompressible input, expansion limits, truncated streams and format compatibility.

[Design reference](../../../docs/adr/0012-transform-boundaries.md) · [Related contract](../../../docs/specifications/container.md)
