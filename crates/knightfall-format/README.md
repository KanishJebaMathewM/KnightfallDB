# Archive format

**Status** — Planned · Phase 2

Owns the .kfdb container, manifest and bounded reader and writer. Compression and encryption are profile transforms with separate interfaces. Their code can stay here until reuse warrants extraction.

- **Planned dependencies** — The codec registry and reviewed digest and transform libraries.
- **Interface** — Inspect headers, validate a manifest, locate a chunk and read or write a versioned archive.
- **Verification** — Test invalid offsets, sizes, flags and revisions, as well as independent decoding and interrupted writes.

[Design reference](../../docs/specifications/container.md) · [Related contract](../../docs/adr/0014-persisted-compatibility.md)
