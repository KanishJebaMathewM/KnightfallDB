# Object service

**Status** — Planned · Phase 6

Owns buckets, multipart upload sessions, conditional publication and verified range downloads. It shares catalog and storage contracts with the database service.

- **Planned dependencies** — Catalog, storage, archive format and bounded job execution.
- **Interface** — Begin, resume, complete or abort an upload and open a verified versioned download.
- **Verification** — Exercise missing parts, conflicts, lost completion responses, range slicing and recovery.

[Design reference](../../docs/api/rest.md) · [Related contract](../../docs/architecture/system.md#external-chunk-commit-and-recovery)
