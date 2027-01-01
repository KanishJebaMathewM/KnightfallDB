# `.kfdb` archive format

**Status** — Implemented draft for revision 1, Phase 2A.

The format crate owns archive headers, manifests, footers, structural bounds, chunk addressing,
integrity verification and bounded file publication. It delegates chunk replay to
`knightfall-codec`.

```rust
use knightfall_format::{
    ArchiveLimits, decode_file, encode_file,
};

let limits = ArchiveLimits::default();
encode_file(
    std::path::Path::new("input.bin"),
    std::path::Path::new("output.kfdb"),
    256 * 1024,
    &limits,
).unwrap();
decode_file(
    std::path::Path::new("output.kfdb"),
    std::path::Path::new("recovered.bin"),
    &limits,
).unwrap();
```

Supported implementation chunk sizes are powers of two from 64 KiB through 1 MiB. The wire
format permits 64 KiB through 16 MiB, but larger target sizes require a later implementation
budget and deliberate codec verification. The default operational chunk size is 256 KiB.

The initial profile uses feature flags `0`, codec 1/revision 1, no compression and no encryption.
BLAKE3 detects accidental damage. It does not authenticate archives against a writer capable of
replacing both content and digests. Chess encoding is not encryption.

New output paths are staged in uniquely named temporary files in the destination directory.
Completed files are published with an atomic no-clobber hard link, followed by temporary-file
cleanup. Existing destinations are preserved. This improves visibility and failure safety but is
not a complete crash-durable publication protocol.

See the [container specification](../../docs/specifications/container.md), [CLI guide](../knightfall-cli/README.md),
and [BLAKE3 third-party notice](../../THIRD_PARTY_NOTICES.md).

## Revision 2 archive profiles

`profile::encode_file` adds raw, Zstandard, XChaCha20-Poly1305 and combined profiles. `ProfileReader` supports inspection, verification, individual chunks and ranges, with bounded resource controls. `profile::decode_file` validates and publishes a complete recovered file. `ArchiveKey` loads or generates a local 32-byte key file. Keep key material out of archives and logs.

[Revision 2 wire specification](../../docs/specifications/container-v2.md) ? [CLI](../knightfall-cli/README.md) ? [Threat model](../../docs/security/threat-model.md)
