# ADR 22 · Idempotent publication and conservative recovery

Status — Phase 2C draft.

Persist pending requests before encoding and hold the writer only for pending and committed metadata transitions. Bind each operation ID to its name, expected head, archive options, and input. Use a generation to isolate concurrent retries and cancellation. The same idempotency ID resolves a committed result after restart without creating another version. Retain published frames on any ambiguous outcome and retain every historical version. Reconciliation observes candidates without reclaiming them. A future sweep requires verified reachability and coordination with active publication. [Storage protocol](../specifications/storage.md#catalog-schema-revision-1)
