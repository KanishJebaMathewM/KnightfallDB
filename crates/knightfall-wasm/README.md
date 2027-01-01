# WebAssembly adapters

**Status** — Planned · Phase 9

Exposes portable replay or archive inspection to browser and offline tooling. Network transport and tenant policy stay with their host.

- **Planned dependencies** — Rust WebAssembly toolchain and portable subsets of chess, codec and format.
- **Interface** — Inspect supported frames, validate moves and surface bounded decoding errors to host languages.
- **Verification** — Compare native and WASM results, malformed-input errors and work limits.

[Design reference](../../docs/adr/0014-persisted-compatibility.md) · [Related contract](../../docs/specifications/chess-codec.md)
